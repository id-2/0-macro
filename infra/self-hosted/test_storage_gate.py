"""python3 -m unittest discover -s infra/self-hosted -p 'test_*.py' (needs openssl)."""
import base64
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).parent))
from storage_gate import object_for, public_numbers, s3_link  # noqa: E402

PUBLIC = "https://app.example.com/local-storage"
PATH = "/local-storage/docs/a%20b%2F%C3%BC.txt"


def key():
    pem = subprocess.run(["openssl", "genrsa", "2048"], check=True, capture_output=True, text=True).stdout
    if "BEGIN PRIVATE KEY" in pem:  # OpenSSL 3 writes PKCS#8 unless told otherwise.
        pem = subprocess.run(["openssl", "rsa", "-traditional"], input=pem, check=True, capture_output=True, text=True).stdout
    return pem


def link(pem, path=PATH, expires=100, query=""):
    resource = f"https://app.example.com{path}{query}"
    policy = '{"Statement":[{"Resource":"%s","Condition":{"DateLessThan":{"AWS:EpochTime":%d}}}]}' % (resource, expires)
    with tempfile.NamedTemporaryFile("w") as f:
        f.write(pem); f.flush()
        raw = subprocess.run(["openssl", "dgst", "-sha1", "-sign", f.name], input=policy.encode(), check=True, capture_output=True).stdout
    signature = base64.b64encode(raw).decode().replace("+", "-").replace("=", "_").replace("/", "~")
    return f"{path}{query}{'&' if query else '?'}Expires={expires}&Signature={signature}&Key-Pair-Id=k"


class GateTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.pem, cls.other = key(), key()
        cls.keys = [public_numbers(cls.pem)]

    def check(self, uri, now=50):
        return object_for(uri, PUBLIC, self.keys, now)

    def test_a_valid_link_names_its_object(self):
        self.assertEqual(self.check(link(self.pem)), "/docs/a b/ü.txt")
        self.assertEqual(self.check(link(self.pem, query="?x=1")), "/docs/a b/ü.txt")

    def test_anything_else_is_refused(self):
        good = link(self.pem)
        for bad in (good.replace("docs", "mail"), good.replace("Expires=100", "Expires=900"), good.replace("Signature=", "Signature=A"),
                    link(self.other), PATH, good.replace("Expires=100", "Expires=\u00b2"), good.replace("Expires=100", "Expires=" + "9" * 5000), good + "&Policy=x", good.replace("&Key-Pair-Id=k", ""),
                    link(self.pem, path="/local-storage/docs/..%2Fmail/x"), link(self.pem, path="/other/docs/x")):
            self.assertIsNone(self.check(bad), bad[:60])
        self.assertIsNone(self.check(good, now=101))

    def test_a_key_in_another_format_is_refused(self):
        pkcs8 = subprocess.run(["openssl", "pkcs8", "-topk8", "-nocrypt"], input=self.pem, check=True, capture_output=True, text=True).stdout
        with self.assertRaises((ValueError, IndexError)):
            public_numbers(pkcs8)

    def test_the_redirect_is_a_get_link_for_that_object_only(self):
        url = s3_link("GET", "/docs/a b/ü.txt", "minio:8333", "ID", "SECRET", 1_700_000_000)
        self.assertTrue(url.startswith("/docs/a%20b/%C3%BC.txt?X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Credential=ID%2F20231114%2F"))
        self.assertNotIn("SECRET", url)
        self.assertNotEqual(url, s3_link("PUT", "/docs/a b/ü.txt", "minio:8333", "ID", "SECRET", 1_700_000_000))


if __name__ == "__main__":
    unittest.main()
