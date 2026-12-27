# Transactional email styling

Repository-owned email templates share a light neutral background, white card,
system sans-serif type, and dark buttons. Keep their shell and spacing consistent
across the different template engines; essential styles are inline and layouts
use presentation tables so the emails do not depend on web fonts or modern CSS.

## Templates

- `templates/digest.html`: notification digest (Askama).
- `../invite_email/templates/`: personal, channel, and team invitations (Askama).
- `../../aws/ses_client/templates/invite_user.html`: organization invitation (Rust replacements).
- `../../../services/authentication_service/src/api/email/_verify_email_template.html`:
  email verification (Rust replacements).
- `../../../services/authentication_service/src/api/merge/_merge_request_template.html`:
  account merge code (Rust replacements).
- `../../../infra/stacks/fusionauth-instance/templates/`: login code and email
  verification (FusionAuth FreeMarker, with the auth service URL supplied by Pulumi).

Mobile welcome/nurture emails are owned by Loops and are not defined here.

## Logo and rollout

Digest and invitation templates use the anonymously readable orange Macro PNG at
`https://static-file-service.rox.one/file/b911aba9-94a6-435c-aa16-8404739f13b0`.
It is 174 × 116, so the templates display it at 54 × 36; keep that 3:2 ratio when
resizing it.

Authentication templates use `https://rox.one/app/rox-mark.png`, served from
`apps/web/public/rox-mark.png`. This static 1024 × 1024 PNG is generated from
`apps/web/public/rox-mark.svg` and scales down in the email template.
Its dark tile keeps the mark legible when an email client changes colors; only the
rounded corners are transparent.
Use the existing SVG as the source when regenerating the raster asset.

Deploy the web asset before rolling out the authentication or FusionAuth templates.
Verify that the public URL returns the PNG; an HTML fallback response is not enough.
FusionAuth template changes require deploying the `fusionauth-instance` stack.

## Preview

With Jinja2 installed, run `python3 crates/email/email_formatting/preview_digest.py`
from the repository root to preview a digest using sample notifications and the
public logo (requires network access). This
convenience preview translates Askama expressions to Jinja2; Rust compilation
and package tests remain the check for production template compatibility.

## Styling reference

Login code and notification digest, rendered with sample data:

![Login code and notification digest styling](previews/transactional-emails.png)
