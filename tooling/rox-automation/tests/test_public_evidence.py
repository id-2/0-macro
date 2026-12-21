from dataclasses import replace
import unittest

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
