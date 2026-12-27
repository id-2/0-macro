---
pr: 33
title: "fix(routines): run only the code its owner confirmed"
date: 2026-12-27
area: "routines"
crates:
  - "scheduled_action_core"
paths:
  - "crates/ai/routines/scheduled_action/core/src/confirmed_plan.rs"
  - "crates/ai/routines/scheduled_action/core/src/service.rs"
  - "crates/ai/routines/scheduled_action/core/src/service/test/confirmed_plans.rs"
severity: user-facing
source: written
---

# fix(routines): run only the code its owner confirmed

## Symptom

An owner could confirm the code of a two-step plan and have other code run. It
took a routine last checked against an older SDK whose code no longer checks.

## Root cause

A confirmed plan is an ordinary run, and an ordinary run brings old code to the
current SDK first: a model rewrites the steps that fail. The plan's version was
compared before that.

## Fix

Confirming checks code from an older SDK and refuses with the checker's problems
when it fails. Code that still checks runs unchanged.

## How it was found

Code review of the release candidate, then a failing test on it.

## Prevention

`code_that_would_be_rewritten_is_not_run_as_confirmed`.

## Prior art

- #165: the check of stored code and what a run finds later can disagree.
