---
pr: 33
title: "fix(email): decode mail that arrives as raw MIME"
date: 2026-12-27
area: "email"
crates:
  - "email_service"
paths:
  - "services/email_service/src/api/email/inbound.rs"
  - "services/email_service/src/outbound/rox_inbound_projection.rs"
severity: user-facing
source: written
---

# fix(email): decode mail that arrives as raw MIME

[#33](https://github.com/rox-one/rox/pull/33).

## Symptom

A letter to a `@rox.one` mailbox that reached `POST /email/inbound` only as raw MIME was stored as its encoded source: base64 or `=D0=9F` instead of the text, and `=?UTF-8?B?...?=` as the subject. Mail clients encode every letter that is not plain English. A letter with a NUL character could not be stored at all, and its sender would retry it for ever.

## Root cause

The endpoint had its own small MIME parser. It split headers and parts and looked at nothing else: no transfer encoding, charset or encoded word. The tests used plain ASCII letters.

## Fix

The parser is `mailparse`, which the rest of the service already uses. The limits on size, parts and depth stay; a letter too costly to parse is caught before that. NUL characters are removed. A subject or address header the caller copied from the letter is decoded too, and an encoded name that holds a comma stays one address. A letter that can't be parsed, or would cost too much, is stored as its source instead of being refused.

## How it was found

Code review of merged pull requests.

## Prevention

Tests deliver a base64, a quoted-printable windows-1251 and a broken body, text that was not encoded, an encoded file name, letters built to stall the parser, and NUL characters.

## Prior art

- `ae4d55eddc` removed NUL characters from provider mail at the database mapping, which this endpoint does not go through.
