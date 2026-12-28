---
pr: 99
title: "fix(skills): keep a body saved during a frontmatter edit"
date: 2026-12-27
area: skills
paths:
  - "crates/ai/skills_registry/core/src/ports.rs"
  - "crates/ai/skills_registry/core/src/service.rs"
  - "crates/ai/skills_registry/core/src/testing.rs"
  - "crates/ai/skills_registry/outbound/src/pg_skills_repo.rs"
crates:
  - "skills_registry"
severity: user-facing
source: written
---

## Symptom

When one person saved a skill's text while another request changed only its
frontmatter, the skill could go back to the old text. The saved text stayed in
the revision history, but the latest revision no longer had it.

## Root cause

Every revision holds the whole body. For an update without a body, the service
copied the body it had read before the repository locked the skill. The lock
only kept revision numbers apart, so the copy could be older than the latest
revision.

## Fix

The service now asks for a revision with the latest body, and the repository
copies the body and its digest after it takes the lock. The service can no
longer pass an old body for such an update.

Two updates that both send a body still append in turn, and the later one is
the latest revision.

## How it was found

Code review of merged changes.

## Prevention

A Postgres test holds the lock with an uncommitted body, waits until the
frontmatter update is blocked, commits, and checks that the new body is kept.

## Prior art

- `53043814ec` (PR 13970): a write derived from a read must be checked, or read
  again, under the row lock.
- `fed3bbfcc0`: added the registry and its lock.
