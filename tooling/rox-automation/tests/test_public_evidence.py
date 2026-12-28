from dataclasses import replace
from contextlib import nullcontext
import hashlib
import io
import json
import threading
import unittest
from unittest.mock import MagicMock, patch

from rox_automation import qa_probe

from rox_automation.evidence import (
    CommandProof,
    CriterionResult,
    EvidenceBundle,
    render_public_evidence_pr_body,
    validate_evidence_pr_body,
)


class PublicEvidenceTests(unittest.TestCase):
    def setUp(self) -> None:
        self.bundle = EvidenceBundle(
            objective="Document the public sample's behavior",
            linear_identifier=None,
            linear_url=None,
            github_issue_number=42,
            slack_permalink=None,
            criteria=[CriterionResult("Sample output", "One row", "One row observed", "PASS", "Sample log")],
            commands=[CommandProof("python3 -m unittest test_sample", 0, 1.2, "One test passed")],
            changed_files=["sample.py"],
            artifacts=["Public sample output"],
            risks=["Only the sample input was checked"],
        )

    def assert_private_evidence_rejected(self, bundle: EvidenceBundle, private_value: str) -> None:
        with self.assertRaises(ValueError) as error:
            render_public_evidence_pr_body(bundle)
        self.assertNotIn(private_value, str(error.exception))

    def test_public_rendering_preserves_all_five_sections_and_evidence(self) -> None:
        body = render_public_evidence_pr_body(self.bundle)
        self.assertTrue(validate_evidence_pr_body(body).ok)
        for observable in (
            "Document the public sample's behavior",
            "Resolves #42",
            "| Sample output | One row | One row observed | **PASS** | Sample log |",
            "| `python3 -m unittest test_sample` | `0` | `1.2s` | One test passed |",
            "`sample.py`",
            "Public sample output",
            "Only the sample input was checked",
        ):
            with self.subTest(observable=observable):
                self.assertIn(observable, body)

    def test_each_structured_private_reference_is_rejected(self) -> None:
        for field, value in (
            ("linear_identifier", "SYNTH-42"),
            ("linear_url", "https://tracker.example.invalid/issue/SYNTH-42"),
            ("slack_permalink", "https://chat.example.invalid/archives/SAMPLE/p000"),
        ):
            with self.subTest(field=field):
                self.assert_private_evidence_rejected(replace(self.bundle, **{field: value}), value)

    def test_configured_literal_in_criterion_is_rejected(self) -> None:
        literal = "synthetic private criterion"
        criterion = replace(self.bundle.criteria[0], observed=literal)
        bundle = replace(self.bundle, criteria=[criterion], extra_privacy_literals=(literal,))
        self.assert_private_evidence_rejected(bundle, literal)

    def test_configured_literal_in_command_is_rejected_even_with_markdown_escaping(self) -> None:
        literal = "synthetic-private | sample"
        command = replace(self.bundle.commands[0], command=f"printf '{literal}'")
        bundle = replace(self.bundle, commands=[command], extra_privacy_literals=(literal,))
        self.assert_private_evidence_rejected(bundle, literal)

    def test_existing_scanner_finding_is_rejected_without_redaction(self) -> None:
        local_path = "/Users/synthetic-example/sample.log"
        self.assert_private_evidence_rejected(replace(self.bundle, artifacts=[local_path]), local_path)


class ReleaseProbeTests(unittest.TestCase):
    route = {
        "id": "release-manifest", "url": "https://old.example.com/build",
        "target": "https://app.example.com/latest",
        "sha256": hashlib.sha256(b"build").hexdigest(),
    }
    moved = b"HTTP/1.1 308 Permanent Redirect\r\nLocation: https://app.example.com/latest\r\n\r\n"
    ok = b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nbuild"

    def test_scenarios_must_be_operator_routes_only(self):
        rows = [
            [], [self.route, self.route], [dict(self.route, verdict="PASS")],
            [self.route, dict(self.route, id="duplicate-route")],
            [self.route, dict(self.route, url=self.route["target"])],
            [dict(self.route, sha256="0" * 63)], [dict(self.route, id="private value")],
        ]
        for url in (
            "http://app.example.com", "https://localhost", "https://foo.local", "https://10.0.0.2",
            "https://[::1]/", "https://foo.example.com/x/../z", "https://foo.example.com/%2e%2e/z",
            "https://foo.example.com/login?foo=bar", "https://foo.example.com/#foo",
            "https://name:pass@example.com/", "https://app.example.com:1234/", "https://app.example.com//",
        ):
            rows.append([dict(self.route, target=url)])
        for invalid in rows:
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                qa_probe.validate_scenarios(invalid)

    def test_non_public_dns_never_connects(self):
        records = [(2, 1, 6, "", ("127.0.0.1", 443))]
        with patch.object(qa_probe.socket, "getaddrinfo", return_value=records), \
                patch.object(qa_probe.socket, "socket") as connect:
            self.assertEqual(qa_probe.probe(self.route)["verdict"], "BLOCKED")
            connect.assert_not_called()

    def test_stalled_dns_is_bounded_even_without_alarm_delivery(self):
        started, release = threading.Event(), threading.Event()
        workers = []

        def stalled(*args, **kwargs):
            workers.append(threading.current_thread())
            started.set()
            release.wait(timeout=2)
            return [(2, 1, 6, "", ("127.0.0.1", 443))]

        with patch.object(qa_probe, "http_deadline", return_value=nullcontext()), \
                patch.object(qa_probe, "DEADLINE", 0.1), \
                patch.object(qa_probe.socket, "getaddrinfo", side_effect=stalled) as resolve, \
                patch.object(qa_probe.socket, "socket") as connect:
            try:
                result = qa_probe.probe(self.route)
                self.assertEqual(result["verdict"], "BLOCKED")
                self.assertLess(result["durationMs"], 1000)
                self.assertTrue(started.wait(timeout=1))
                self.assertTrue(workers[0].daemon)
                self.assertEqual(qa_probe.probe(self.route)["verdict"], "BLOCKED")
                resolve.assert_called_once()
            finally:
                release.set()
                for worker in workers:
                    if worker is not threading.current_thread():
                        worker.join(timeout=1)
                        self.assertFalse(worker.is_alive())
            self.assertEqual(qa_probe.probe(self.route)["verdict"], "BLOCKED")
            self.assertEqual(resolve.call_count, 2)
            connect.assert_not_called()

    def test_read_only_replay_cannot_approve_incomplete_evidence(self):
        old = {
            "url": "old.example.com/build", "expected": "app.example.com/latest", "first": 308,
            "direct308": True, "target": "app.example.com/latest", "finalStatus": 200,
        }
        self.assertEqual(qa_probe.classify(old), "BLOCKED")
        self.assertEqual(qa_probe.classify(dict(old, contentMatches=True)), "BLOCKED")
        self.assertEqual(qa_probe.classify(dict(old, hopCount=1)), "BLOCKED")
        self.assertEqual(qa_probe.classify(dict(old, hopCount=1, contentMatches=True)), "BLOCKED")
        self.assertEqual(qa_probe.classify(dict(old, first=307)), "ROUTE_FAIL")
        self.assertEqual(qa_probe.classify(dict(old, finalStatus=404)), "HTTP_FAIL")

    def test_only_exact_route_and_bytes_pass_real_http_parser(self):
        direct = dict(self.route, url=self.route["target"])
        for scenario, stream, expected in (
            (direct, [self.ok], "PASS"),
            (direct, [self.moved], "ROUTE_FAIL"),
            (self.route, [self.ok], "ROUTE_FAIL"),
            (self.route, [self.moved, self.ok], "PASS"),
            (self.route, [self.moved, self.moved], "ROUTE_FAIL"),
            (self.route, [self.moved.replace(b"app.example", b"other.example")], "ROUTE_FAIL"),
            (self.route, [self.moved.replace(b"308", b"307")], "ROUTE_FAIL"),
            (self.route, [self.moved, b"HTTP/1.1 404 Not Found\r\n\r\nprivate"], "HTTP_FAIL"),
            (self.route, [self.moved, self.ok.replace(b"build", b"other")], "CONTENT_FAIL"),
            (self.route, [self.moved, self.ok[:-1]], "BLOCKED"),
            (direct, [self.ok.replace(b"5", b"999999999")], "BLOCKED"),
            (direct, [self.ok.replace(b"Length: 5", b"Length: 5\r\nContent-Length: 4")], "BLOCKED"),
        ):
            sockets = []

            def connect(connection):
                connection.sock = MagicMock()
                connection.sock.makefile.return_value = io.BytesIO(stream[len(sockets)])
                sockets.append(connection.sock)

            with self.subTest(stream=stream), patch.object(qa_probe._PublicHTTPS, "connect", connect):
                result = qa_probe.probe(scenario)
                self.assertEqual(result["verdict"], expected)
                self.assertEqual(len(sockets), len(stream))
                self.assertNotIn("private", json.dumps(result))
                self.assertNotIn("example.com", json.dumps(result))
                spans = set()
                for i, sock in enumerate(sockets):
                    request = sock.sendall.call_args.args[0]
                    self.assertIn(b"\r\nUser-Agent: Rox-Release-QA/1.0\r\n", request)
                    trace = request.split(b"\r\ntraceparent: ")[1].split(b"\r\n")[0].decode()
                    self.assertRegex(trace, rf"^00-{result['traceId']}-[a-f0-9]{{16}}-01$")
                    self.assertNotIn(trace, spans)
                    spans.add(trace)
                    if i == 1 or scenario is direct:
                        self.assertIn(b"GET /latest HTTP/1.1\r\nHost: app.example.com", request)
                    else:
                        self.assertIn(b"GET /build HTTP/1.1\r\nHost: old.example.com", request)
