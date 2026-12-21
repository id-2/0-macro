// `page.mjs` on a page made of a few stand-ins for elements. Run with
// `node --test` on this file; nothing else is needed.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { beforeEach, test } from "node:test";

const source = readFileSync(new URL("./page.mjs", import.meta.url), "utf8");
const page = (0, eval)(source);

function fakeStyle() {
  const set = new Map();
  return {
    getPropertyValue: (name) => set.get(name)?.[0] ?? "",
    getPropertyPriority: (name) => set.get(name)?.[1] ?? "",
    setProperty: (name, value, priority) =>
      value ? set.set(name, [value, priority]) : set.delete(name),
  };
}

class FakeElement {
  constructor(tag, attributes = {}, text = "") {
    this.tagName = tag.toUpperCase();
    this.attributes = attributes;
    this.textContent = text;
    this.innerText = text;
    this.type = attributes.type ?? "";
    this.value = "";
    this.maxLength = -1;
    this.isConnected = true;
    this.isContentEditable = false;
    this.form = null;
    this.style = fakeStyle();
  }
  getAttribute(name) {
    return this.attributes[name] ?? null;
  }
  getRootNode() {
    return globalThis.document;
  }
  getClientRects() {
    return [1];
  }
  getBoundingClientRect() {
    return { left: 0, top: 0, width: 10, height: 10 };
  }
  matches() {
    return true;
  }
  closest() {
    return null;
  }
  querySelector() {
    return null;
  }
  querySelectorAll() {
    return [];
  }
  scrollIntoView() {}
  focus() {}
}
class HTMLInputElement extends FakeElement {}
class HTMLTextAreaElement extends FakeElement {}
class HTMLSelectElement extends FakeElement {}
class HTMLAnchorElement extends FakeElement {}
class HTMLIFrameElement extends FakeElement {}
class HTMLFormElement extends FakeElement {}

const button = (text, attributes = {}) =>
  new FakeElement("button", { type: "button", ...attributes }, text);

/** Put `elements` on the page, in one form. */
function show(...elements) {
  const form = new HTMLFormElement("form");
  form.elements = elements;
  form.sent = [];
  form.requestSubmit = (pressed) => form.sent.push(pressed);
  for (const element of elements) element.form = form;
  Object.assign(globalThis.document, {
    querySelectorAll: () => elements,
    elementFromPoint: () => elements.at(-1),
    forms: [form],
  });
  return form;
}

const read = () => page({ op: "read", max: 50, maxText: 100 });
const refOf = (name) =>
  read().elements.find((element) => element.name === name).ref;
/** A command as an approved step sends it. */
const step = (op, ref, name, more = {}) =>
  page({ op, ref, name, role: "button", host: "shop.example.com", ...more });

beforeEach(() => {
  delete globalThis.__rox;
  Object.assign(globalThis, {
    HTMLInputElement,
    HTMLTextAreaElement,
    HTMLSelectElement,
    HTMLAnchorElement,
    HTMLIFrameElement,
    HTMLFormElement,
    getComputedStyle: (element) => ({
      display: "block",
      visibility: element.style.getPropertyValue("visibility") || "visible",
    }),
    addEventListener: () => {},
    location: { hostname: "Shop.Example.com." },
    document: { title: "Shop", body: new FakeElement("body") },
  });
});

test("a step cut short between hiding and showing leaves nothing hidden", () => {
  for (const op of ["read", "idle", "locate", "fill", "submit"]) {
    delete globalThis.__rox;
    const secret = new HTMLInputElement("input", { type: "password" });
    const go = button("Go on", { type: "submit" });
    show(secret, go);
    const ref = refOf("Go on");
    page({ op: "mask" });
    assert.equal(secret.style.getPropertyValue("visibility"), "hidden");

    const answer =
      op === "read"
        ? read()
        : op === "idle"
          ? page({ op })
          : step(op, ref, "Go on");
    assert.equal(secret.style.getPropertyValue("visibility"), "", op);
    // The form still counts as one with a password in it.
    if (op !== "read" && op !== "idle") assert.equal(answer.why, "password", op);
  }
});

test("only what was named is used, and only on the site that was named", () => {
  const next = button("Next");
  show(next);
  const ref = refOf("Next");
  assert.equal(step("locate", ref, "Next").ok, true);
  assert.equal(step("locate", ref, "Add to cart").why, "mismatch");
  assert.equal(step("locate", ref, "Next", { role: "link" }).why, "mismatch");
  const elsewhere = { host: "evil.net" };
  assert.equal(step("locate", ref, "Next", elsewhere).why, "elsewhere");
  next.innerText = "Delete all";
  assert.equal(step("locate", ref, "Next").why, "changed");
});

test("a new reading leaves an approved step what it was for", () => {
  const next = button("Next");
  show(next);
  const approved = "an-older-reading-1";
  read();
  assert.equal(step("locate", approved, "Next").ok, true);

  // Which of two is meant, nobody can tell.
  show(next, button("Next"));
  read();
  assert.equal(step("locate", approved, "Next").why, "missing");

  // Nor does anything go on by name once the owner had the browser.
  show(next);
  read();
  page({ op: "idle" });
  assert.equal(step("locate", approved, "Next").why, "missing");
});

test("a form is sent by its own button, which is what the owner approved", async () => {
  const field = new HTMLInputElement("input", { type: "text", name: "city" });
  const send = button("Save", { type: "submit" });
  const form = show(field, send);
  const byField = step("submit", refOf("city"), "city", { role: "textbox" });
  assert.equal(byField.why, "name_button");
  assert.equal(step("submit", refOf("Save"), "Save").ok, true);
  await new Promise((done) => setTimeout(done, 5));
  assert.deepEqual(form.sent, [send]);
});
