#!/usr/bin/env python3
"""Turns the storage's webhook into the S3 "object created" messages services read.

AWS S3 tells SQS about every upload; SeaweedFS only calls a webhook. Without
this step an uploaded document is never finalized. A failed delivery is answered
with 502, so the storage sends it again. Standard library only.

Environment: BUCKET_QUEUES, `bucket=queue URL` pairs separated by spaces.
"""
import json, os, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import quote_plus, urlencode
from urllib.request import Request, urlopen

# The local queue server only reads the region and account from this header.
QUEUE_AUTH = "AWS4-HMAC-SHA256 Credential=test/20260101/us-east-1/sqs/aws4_request, SignedHeaders=host, Signature=none"


def uploaded_object(event):
    """(bucket, key, size) of a finished upload, or None for any other change."""
    entry = (event.get("message") or {}).get("new_entry")
    root, _, path = event.get("key", "").partition("/buckets/")
    bucket, _, key = path.partition("/")
    if root or not key or not entry or entry.get("is_directory") or key.startswith(".uploads/"):
        return None
    return bucket, key, (entry.get("attributes") or {}).get("file_size", 0)


def s3_message(bucket, key, size, now):
    who = {"principalId": "storage"}
    return json.dumps({"Records": [{
        "eventVersion": "2.1", "eventSource": "aws:s3", "awsRegion": "us-east-1",
        "eventTime": time.strftime("%Y-%m-%dT%H:%M:%S.000Z", time.gmtime(now)), "eventName": "ObjectCreated:Put",
        "userIdentity": who, "requestParameters": {"sourceIPAddress": "127.0.0.1"},
        "responseElements": {"x-amz-request-id": "", "x-amz-id-2": ""},
        "s3": {"s3SchemaVersion": "1.0", "configurationId": "storage-events",
               "bucket": {"name": bucket, "ownerIdentity": who, "arn": f"arn:aws:s3:::{bucket}"},
               "object": {"key": quote_plus(key, safe="/"), "size": size, "eTag": "", "sequencer": ""}}}]})


def send(queue_url, body):
    form = urlencode({"Action": "SendMessage", "Version": "2012-11-05", "MessageBody": body}).encode()
    with urlopen(Request(queue_url, data=form, headers={"Authorization": QUEUE_AUTH}), timeout=8):
        pass


def main():
    queues = dict(pair.split("=", 1) for pair in os.environ["BUCKET_QUEUES"].split())

    class Events(BaseHTTPRequestHandler):
        def do_POST(self):
            status = 204
            try:
                found = uploaded_object(json.loads(self.rfile.read(int(self.headers.get("Content-Length", 0)))))
                if found and found[0] not in queues:
                    print(f"no queue for bucket {found[0]}", flush=True)
                elif found:
                    send(queues[found[0]], s3_message(*found, time.time()))
            except OSError as error:
                print(f"queue unavailable: {error}", flush=True)
                status = 502
            except ValueError:
                status = 400
            self.send_response(status)
            self.send_header("Content-Length", "0")
            self.end_headers()

        def log_message(self, *_):
            """Object keys can hold an account name, so nothing is logged."""

    print(f"storage events ready, {len(queues)} buckets", flush=True)
    ThreadingHTTPServer(("", 8080), Events).serve_forever()


if __name__ == "__main__":
    main()
