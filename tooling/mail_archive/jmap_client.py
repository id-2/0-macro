"""Small authenticated JMAP transport for an explicitly chosen mail account."""

import base64
import http.client
import ipaddress
import json
import os
import re
import stat
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid

CORE = "urn:ietf:params:jmap:core"
MAIL = "urn:ietf:params:jmap:mail"
LIMIT = 34 * 1024 * 1024
CREDENTIAL_LIMIT = 64 * 1024


class TransferError(ValueError):
    """Only a bounded reason code may cross the CLI output boundary."""


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def normalize_keywords(value):
    """RFC 8621 section 4.1.1 uses case-insensitive IMAP atoms."""
    if not isinstance(value, dict):
        raise TransferError("invalid_keyword_mapping")
    result = {}
    for keyword, enabled in value.items():
        if (
            not isinstance(keyword, str)
            or not 1 <= len(keyword) <= 255
            or enabled is not True
            or any(not 33 <= ord(c) <= 126 or c in '(){]%*"\\' for c in keyword)
        ):
            raise TransferError("invalid_keyword_mapping")
        result[keyword.lower()] = True
    return result


def origin(url):
    if not isinstance(url, str):
        raise TransferError("invalid_url")
    try:
        parts = urllib.parse.urlsplit(url)
        host = parts.hostname
        port = parts.port
    except ValueError:
        raise TransferError("invalid_url") from None
    if (
        parts.scheme not in ("http", "https")
        or not host
        or parts.username is not None
        or parts.password is not None
        or parts.fragment
    ):
        raise TransferError("invalid_url")
    return (
        parts.scheme,
        host.lower(),
        port if port is not None else (443 if parts.scheme == "https" else 80),
    )


def private_json(path, *, limit=LIMIT):
    if type(limit) is not int or not 0 < limit <= LIMIT:
        raise TransferError("invalid_file_limit")
    if os.name != "posix":
        raise TransferError("file_not_private")
    try:
        fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    except (OSError, ValueError):
        raise TransferError("file_not_private") from None
    try:
        info = os.fstat(fd)
        if (
            not stat.S_ISREG(info.st_mode)
            or info.st_uid != os.getuid()
            or info.st_mode & 0o077
        ):
            raise TransferError("file_not_private")
        if info.st_size > limit:
            raise TransferError("file_too_large")
        # Validate and read the same open file even if its path is replaced.
        with os.fdopen(fd, "rb", closefd=False) as source:
            data = source.read(limit + 1)
    except OSError:
        raise TransferError("file_unreadable") from None
    finally:
        os.close(fd)
    if len(data) > limit:
        raise TransferError("file_too_large")
    try:
        value = json.loads(data)
    except (ValueError, UnicodeError, RecursionError):
        raise TransferError("invalid_json") from None
    if not isinstance(value, dict):
        raise TransferError("invalid_json_object")
    return value


def credentials(path):
    value = private_json(path, limit=CREDENTIAL_LIMIT)
    if (
        set(value) == {"bearer"}
        and isinstance(value["bearer"], str)
        and value["bearer"]
    ):
        token = "Bearer " + value["bearer"]
    elif set(value) == {"username", "password"} and all(
        isinstance(v, str) and v for v in value.values()
    ):
        if ":" in value["username"]:
            raise TransferError("invalid_credentials")
        raw = (value["username"] + ":" + value["password"]).encode()
        token = "Basic " + base64.b64encode(raw).decode()
    else:
        raise TransferError("invalid_credentials")
    if "\n" in token or "\r" in token:
        raise TransferError("invalid_credentials")
    return token


class HttpTransport:
    """Bounded authenticated requests pinned to one explicitly chosen origin."""

    def __init__(self, root_url, authorization, *, allow_loopback_http=False):
        self.origin = origin(root_url)
        if self.origin[0] == "http":
            try:
                local = ipaddress.ip_address(self.origin[1]).is_loopback
            except ValueError:
                local = False
            if not allow_loopback_http or not local:
                raise TransferError("https_required")
        self.auth = authorization
        handlers = [NoRedirect()]
        if self.origin[0] == "http":
            # Explicit test traffic must stay on loopback even when the shell
            # supplies HTTP_PROXY without a corresponding NO_PROXY exemption.
            handlers.append(urllib.request.ProxyHandler({}))
        self.opener = urllib.request.build_opener(*handlers)
        if (
            not isinstance(authorization, str)
            or not authorization.isascii()
            or any(ord(c) < 32 or ord(c) == 127 for c in authorization)
        ):
            raise TransferError("invalid_credentials")
        self.trace_id = uuid.uuid4().hex
        self.events = []

    def request(
        self,
        method,
        url,
        body=None,
        *,
        mime="application/json",
        binary=False,
        discovery=False,
    ):
        if origin(url) != self.origin:
            raise TransferError("endpoint_origin_changed")
        started = time.monotonic()
        phase = (
            "download"
            if binary
            else "upload"
            if mime in ("message/rfc822", "application/octet-stream")
            else method.lower()
        )
        try:
            for redirect in range(4):
                request = urllib.request.Request(
                    url,
                    data=body,
                    method=method,
                    headers={
                        "Authorization": self.auth,
                        "Content-Type": mime,
                        "traceparent": f"00-{self.trace_id}-{uuid.uuid4().hex[:16]}-01",
                    },
                )
                try:
                    with self.opener.open(request, timeout=30) as response:
                        raw = response.read(LIMIT + 1)
                    if len(raw) > LIMIT:
                        raise TransferError("response_too_large")
                    if binary:
                        return raw
                    try:
                        value = json.loads(raw)
                    except (ValueError, UnicodeError, RecursionError):
                        raise TransferError("invalid_response") from None
                    if not isinstance(value, dict):
                        raise TransferError("invalid_response")
                    return value
                except urllib.error.HTTPError as exc:
                    if (
                        discovery
                        and method == "GET"
                        and exc.code in (301, 302, 303, 307, 308)
                        and redirect < 3
                    ):
                        next_url = urllib.parse.urljoin(
                            url, exc.headers.get("Location", "")
                        )
                        if next_url == url or origin(next_url) != self.origin:
                            raise TransferError("redirect_rejected") from None
                        url = next_url
                        continue
                    raise TransferError(f"http_{exc.code}") from None
            raise TransferError("redirect_rejected")
        except (
            urllib.error.URLError,
            TimeoutError,
            ConnectionError,
            OSError,
            http.client.HTTPException,
        ):
            raise TransferError("transport_failed") from None
        finally:
            self.events.append(
                {
                    "phase": phase,
                    "duration_ms": round((time.monotonic() - started) * 1000),
                }
            )


class Client(HttpTransport):
    def __init__(
        self, session_url, auth_file, account_id, *, allow_loopback_http=False
    ):
        super().__init__(
            session_url, credentials(auth_file), allow_loopback_http=allow_loopback_http
        )
        self.account_id = account_id
        self.session_url = session_url
        self.session = self.request("GET", session_url, discovery=True)
        accounts = self.session.get("accounts")
        capabilities = self.session.get("capabilities", {})
        if not isinstance(accounts, dict) or not isinstance(capabilities, dict):
            raise TransferError("invalid_session_response")
        core = capabilities.get(CORE, {})
        if not isinstance(core, dict):
            raise TransferError("invalid_session_response")
        self.upload_limit = core.get("maxSizeUpload")
        if self.upload_limit is not None and (
            type(self.upload_limit) is not int or self.upload_limit < 0
        ):
            raise TransferError("invalid_session_response")
        account = accounts.get(account_id)
        if not isinstance(account, dict) or account.get("isReadOnly") is not False:
            raise TransferError("account_not_writable")
        account_capabilities = account.get("accountCapabilities", {})
        if not isinstance(account_capabilities, dict):
            raise TransferError("invalid_session_response")
        if MAIL not in account_capabilities:
            raise TransferError("mail_capability_missing")
        if not isinstance(account_capabilities[MAIL], dict):
            raise TransferError("invalid_session_response")
        for key in ("apiUrl", "uploadUrl", "downloadUrl"):
            url = self.session.get(key)
            if not isinstance(url, str) or origin(url) != self.origin:
                raise TransferError("endpoint_origin_changed")
        self.endpoints = {
            key: self.session[key] for key in ("apiUrl", "uploadUrl", "downloadUrl")
        }

    def call(self, name, args):
        tag = uuid.uuid4().hex
        payload = {
            "using": [CORE, MAIL],
            "methodCalls": [[name, {"accountId": self.account_id, **args}, tag]],
        }
        response = self.request(
            "POST", self.session["apiUrl"], json.dumps(payload).encode()
        )
        replies = response.get("methodResponses")
        if not isinstance(replies, list):
            raise TransferError("invalid_method_response")
        matches = [
            r for r in replies if isinstance(r, list) and len(r) == 3 and r[2] == tag
        ]
        if len(matches) != 1 or not isinstance(matches[0][1], dict):
            raise TransferError("invalid_method_response")
        result = matches[0]
        if result[0] == "error":
            code = result[1].get("type", "unknown")
            if not isinstance(code, str) or not re.fullmatch("[A-Za-z]{1,64}", code):
                code = "unknown"
            raise TransferError("method_" + code)
        if result[0] != name or result[1].get("accountId") != self.account_id:
            raise TransferError("method_account_mismatch")
        return result[1]

    def template(self, key, **values):
        url = self.session[key]
        for name, value in {"accountId": self.account_id, **values}.items():
            url = url.replace("{" + name + "}", urllib.parse.quote(value, safe=""))
        if "{" in url or "}" in url or origin(url) != self.origin:
            raise TransferError("invalid_endpoint_template")
        return url

    def upload(self, raw):
        if self.upload_limit is not None and len(raw) > self.upload_limit:
            raise TransferError("server_upload_limit")
        response = self.request(
            "POST", self.template("uploadUrl"), raw, mime="message/rfc822"
        )
        if (
            response.get("accountId") != self.account_id
            or type(response.get("size")) is not int
            or response.get("size") != len(raw)
            or not isinstance(response.get("blobId"), str)
            or not response["blobId"]
        ):
            raise TransferError("invalid_upload_response")
        return response["blobId"]

    def get_email(self, email_id):
        response = self.call(
            "Email/get",
            {
                "ids": [email_id],
                "properties": [
                    "id",
                    "blobId",
                    "size",
                    "mailboxIds",
                    "keywords",
                    "receivedAt",
                ],
            },
        )
        rows = response.get("list")
        if (
            response.get("notFound")
            or not isinstance(rows, list)
            or len(rows) != 1
            or not isinstance(rows[0], dict)
            or rows[0].get("id") != email_id
        ):
            raise TransferError("email_missing")
        if not isinstance(rows[0].get("blobId"), str) or not rows[0]["blobId"]:
            raise TransferError("invalid_email_response")
        return rows[0]

    def download(self, blob_id):
        return self.request(
            "GET",
            self.template(
                "downloadUrl", blobId=blob_id, name="message.eml", type="message/rfc822"
            ),
            binary=True,
        )

    def lookup(self, marker):
        response = self.call(
            "Email/query", {"filter": {"hasKeyword": marker}, "limit": 2}
        )
        ids = response.get("ids")
        if (
            not isinstance(ids, list)
            or len(ids) > 1
            or any(not isinstance(i, str) for i in ids)
        ):
            raise TransferError("ambiguous_remote_result")
        return ids[0] if ids else None

    def mailboxes(self):
        response = self.call(
            "Mailbox/get", {"properties": ["id", "name", "parentId", "myRights"]}
        )
        rows = response.get("list")
        if not isinstance(rows, list) or any(
            not isinstance(row, dict)
            or not isinstance(row.get("id"), str)
            or not row["id"]
            or not isinstance(row.get("name"), str)
            or (
                row.get("parentId") is not None and not isinstance(row["parentId"], str)
            )
            or not isinstance(row.get("myRights"), dict)
            for row in rows
        ):
            raise TransferError("invalid_mailbox_response")
        return rows
