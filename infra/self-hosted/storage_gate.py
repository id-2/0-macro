#!/usr/bin/env python3
"""Checks CloudFront-style signed file links and redirects them to the storage.

A self-hosted stack has no CloudFront, yet the services hand out links signed
for one (`Expires`, `Signature`, `Key-Pair-Id`). The proxy sends such a link
here; a valid one is answered with a redirect to a short-lived S3 link, any
other with 403. Standard library only.

Environment: PUBLIC_URL (the storage's public prefix), S3_HOST (the host the
storage sees), S3_ACCESS_KEY, S3_SECRET_KEY, and SIGNER_KEY_* with the PKCS#1
PEM keys the services sign with.
"""
import base64, hashlib, hmac, os, re, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import quote, unquote, urlsplit

SHA1_PREFIX = bytes.fromhex("3021300906052b0e03021a05000414")
LINK_SECONDS = 300
EXPIRES = re.compile(r"[0-9]{1,12}")


def public_numbers(pem):
    """Modulus and exponent of a PKCS#1 private key: the 2nd and 3rd integers."""
    der = base64.b64decode("".join(l for l in pem.split("\n") if l.strip() and "-----" not in l))

    def head(i):
        size = der[i + 1]
        if size < 128:
            return i + 2, size
        n = size & 127
        return i + 2 + n, int.from_bytes(der[i + 2:i + 2 + n], "big")

    i, _ = head(0)
    numbers = []
    while len(numbers) < 3:
        i, size = head(i)
        numbers.append(int.from_bytes(der[i:i + size], "big"))
        i += size
    _, modulus, exponent = numbers
    if modulus.bit_length() < 2048 or exponent != 65537:
        raise ValueError("a signer key is not a PKCS#1 RSA key of at least 2048 bits")
    return modulus, exponent


def signed_by(keys, resource, expires, signature):
    policy = '{"Statement":[{"Resource":"%s","Condition":{"DateLessThan":{"AWS:EpochTime":%d}}}]}' % (resource, expires)
    try:
        raw = base64.b64decode(signature.replace("-", "+").replace("_", "=").replace("~", "/"), validate=True)
    except ValueError:
        return False
    tail = SHA1_PREFIX + hashlib.sha1(policy.encode()).digest()
    for n, e in keys:
        size = (n.bit_length() + 7) // 8
        want = b"\0\1" + b"\xff" * (size - len(tail) - 3) + b"\0" + tail
        if len(raw) == size and hmac.compare_digest(pow(int.from_bytes(raw, "big"), e, n).to_bytes(size, "big"), want):
            return True
    return False


def object_for(uri, public_url, keys, now):
    """`/bucket/key` a signed public URI names, or None when it is not valid."""
    path, _, query = uri.partition("?")
    parts = [p for p in query.split("&") if p]
    fields = dict(p.partition("=")[::2] for p in parts if p.split("=")[0] in ("Expires", "Signature", "Key-Pair-Id"))
    rest = "&".join(p for p in parts if p.split("=")[0] not in ("Expires", "Signature", "Key-Pair-Id"))
    base = urlsplit(public_url)
    if len(fields) != 3 or not EXPIRES.fullmatch(fields["Expires"]) or not path.startswith(base.path + "/"):
        return None
    expires = int(fields["Expires"])
    resource = f"{base.scheme}://{base.netloc}{path}" + (f"?{rest}" if rest else "")
    if expires < now or '"' in resource or not signed_by(keys, resource, expires, fields["Signature"]):
        return None
    name = unquote(path[len(base.path):])
    return None if any(p in ("", ".", "..") for p in name.split("/")[1:]) else name


def s3_link(method, name, host, access, secret, now, region="us-east-1"):
    stamp = time.strftime("%Y%m%dT%H%M%SZ", time.gmtime(now))
    scope = f"{stamp[:8]}/{region}/s3/aws4_request"
    path = quote(name, safe="/~")
    query = "&".join(f"{k}={quote(v, safe='~')}" for k, v in (
        ("X-Amz-Algorithm", "AWS4-HMAC-SHA256"), ("X-Amz-Credential", f"{access}/{scope}"), ("X-Amz-Date", stamp),
        ("X-Amz-Expires", str(LINK_SECONDS)), ("X-Amz-SignedHeaders", "host")))
    request = f"{method}\n{path}\n{query}\nhost:{host}\n\nhost\nUNSIGNED-PAYLOAD"
    key = ("AWS4" + secret).encode()
    for part in scope.split("/"):
        key = hmac.new(key, part.encode(), hashlib.sha256).digest()
    text = f"AWS4-HMAC-SHA256\n{stamp}\n{scope}\n{hashlib.sha256(request.encode()).hexdigest()}"
    return f"{path}?{query}&X-Amz-Signature={hmac.new(key, text.encode(), hashlib.sha256).hexdigest()}"


def main():
    env = os.environ
    public_url = env["PUBLIC_URL"].rstrip("/")
    keys = [public_numbers(v.replace("\\n", "\n")) for k, v in env.items() if k.startswith("SIGNER_KEY_") and v.strip()]
    if not keys:
        raise SystemExit("no SIGNER_KEY_* is set, so every link would be refused")

    class Gate(BaseHTTPRequestHandler):
        def do_GET(self):
            now = int(time.time())
            name = object_for(self.headers.get("X-Original-Uri", ""), public_url, keys, now)
            if name is None:
                self.send_response(403)
                self.send_header("Content-Length", "0")
            else:
                link = s3_link(self.command, name, env["S3_HOST"], env["S3_ACCESS_KEY"], env["S3_SECRET_KEY"], now)
                self.send_response(302)
                self.send_header("Location", public_url + link)
                self.send_header("Cache-Control", "no-store")
                self.send_header("Content-Length", "0")
            self.end_headers()

        do_HEAD = do_GET

        def log_message(self, *_):
            """Links are secrets, so nothing is logged."""

    print(f"storage gate ready, {len(keys)} signer keys", flush=True)
    ThreadingHTTPServer(("", 8080), Gate).serve_forever()


if __name__ == "__main__":
    main()
