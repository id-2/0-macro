// What runs inside the page, in a world of its own that the page's scripts
// neither see nor change. Called with one command at a time.
//
// Reading a page numbers what can be used on it and keeps the elements here, so
// a ref names the same element until the next reading. Refs, names and roles
// are ported from OpenBot's extension/src/background/bot-browser/page-script.ts
// (MIT License, Copyright CopilotKit, commit b27a51f0c24d).
//
// What is typed in a field never leaves this function.
(command) => {
  const world = (globalThis.__rox ??= { refs: new Map(), masked: [] });

  // Letters that show nothing, or turn text around, would hide a word from the
  // patterns below and from the owner, who approves by an element's name.
  const UNSEEN =
    /[\u00ad\u061c\u180e\u200b-\u200f\u202a-\u202e\u2060-\u206f\ufeff]/g;
  const tidy = (value) =>
    String(value ?? "")
      .replace(UNSEEN, "")
      .replace(/\s+/g, " ")
      .trim();

  // The same, cut where it gets long. The end says that it was cut.
  const LONGEST = 200;
  const clean = (value) => {
    const text = tidy(value);
    return text.length <= LONGEST
      ? text
      : `${text.slice(0, LONGEST - 1).replace(/[\ud800-\udbff]$/, "")}…`;
  };

  const isButtonInput = (element) =>
    element instanceof HTMLInputElement &&
    ["button", "submit", "reset", "image"].includes(element.type);

  const nameOf = (element) => {
    const aria = clean(element.getAttribute("aria-label"));
    if (aria) return aria;
    const labelledBy = element.getAttribute("aria-labelledby");
    if (labelledBy) {
      const root = element.getRootNode();
      const text = clean(
        labelledBy
          .split(/\s+/)
          .map((id) => root.getElementById?.(id)?.textContent ?? "")
          .join(" "),
      );
      if (text) return text;
    }
    if (
      element instanceof HTMLInputElement ||
      element instanceof HTMLTextAreaElement ||
      element instanceof HTMLSelectElement
    ) {
      if (isButtonInput(element) && element.type !== "image") {
        return (
          clean(element.value) || (element.type === "submit" ? "Submit" : "")
        );
      }
      const label = clean(
        [...(element.labels ?? [])].map((each) => each.textContent).join(" "),
      );
      if (label) return label;
      if (isButtonInput(element)) return clean(element.alt);
      return (
        clean(element.getAttribute("placeholder")) ||
        clean(element.getAttribute("title")) ||
        clean(element.getAttribute("name"))
      );
    }
    // The text of an editable element is what was typed there.
    if (element.isContentEditable) return clean(element.getAttribute("title"));
    const text = clean(element.innerText ?? element.textContent);
    if (text) return text;
    const image = element.querySelector("img[alt]");
    if (image) return clean(image.getAttribute("alt"));
    return clean(element.getAttribute("title"));
  };

  const roleOf = (element) => {
    const explicit = element.getAttribute("role")?.trim().split(/\s+/)[0];
    // The owner reads it, so the page can't put words of its own there.
    if (/^[a-z]{1,20}$/.test(explicit ?? "")) return explicit;
    const tag = element.tagName.toLowerCase();
    if (tag === "a") return "link";
    if (tag === "button" || tag === "summary") return "button";
    if (tag === "select") return "combobox";
    if (tag === "textarea") return "textbox";
    if (element instanceof HTMLInputElement) {
      if (["checkbox", "radio"].includes(element.type)) return element.type;
      if (isButtonInput(element)) return "button";
      if (element.type === "range") return "slider";
      if (element.type === "search") return "searchbox";
      return "textbox";
    }
    if (element.isContentEditable) return "textbox";
    return "generic";
  };

  const isField = (element) =>
    element instanceof HTMLTextAreaElement ||
    element instanceof HTMLSelectElement ||
    element.isContentEditable === true ||
    (element instanceof HTMLInputElement &&
      !isButtonInput(element) &&
      !["checkbox", "radio", "hidden"].includes(element.type));

  const isShown = (element) => {
    if (element.getClientRects().length === 0) return false;
    const style = getComputedStyle(element);
    return style.visibility !== "hidden" && style.display !== "none";
  };

  // The words of a text or an identifier, in lowercase between single spaces:
  // " app otp " for `app_otp`, " otp code 1 " for `otpCode1`. The patterns
  // below are for these. `\b` would not do: to it "_" is a letter and a
  // Russian letter is none.
  const words = (text) => {
    const spaced = tidy(text)
      .normalize("NFKC")
      .replace(/(\p{Ll})(\p{Lu})/gu, "$1 $2")
      .replace(/(\p{Lu})(\p{Lu}\p{Ll})/gu, "$1 $2")
      .replace(/(\p{L})(\p{N})/gu, "$1 $2")
      .toLowerCase()
      .replace(/[^\p{L}\p{N}]+/gu, " ")
      .trim();
    return ` ${spaced} `;
  };

  const PASSWORD =
    /passwor[dt]|passwd|passphrase|парол| pwd | (user|login|old|new|my|current|confirm) pass /u;
  const CARD =
    / cc (number|num|csc|exp|name|given|additional|family|type) | card (number|num|no|holder|holders|expir\p{L}*|cvc|cvv|code|pin) | cardholder| (cardnumber|cardnum|cardexpiry|ccnumber|ccnum|cvc|cvv|csc|iban) | mm (yy|yyyy) |номер карты|срок действия карты/u;
  // A code that was sent, whatever else the field says.
  const SENT_CODE =
    / (otp|totp|hotp|2fa|mfa|passcode|onetime|smscode|authcode|otpcode) | one time | (verification|verify|security|confirmation|confirm|authentication|authenticator|auth|sms|login|signin|access|recovery|backup) (code|codes|pin) |одноразов|проверочный код|код (подтвержд|безопасн|проверк|доступ|вход|из )/u;
  const ANY_CODE =
    / (code|codes|pin|pincode|digit|код|кода|кодом|пин|пинкод) | \p{N}+ (digits|digit|значн\p{L}*|цифр\p{L}*) /u;
  // Codes that are no secret.
  const PUBLIC_CODE =
    / (promo|promotional|promocode|coupon|discount|voucher|referral|zip|zipcode|postal|postcode|country) | (area|dial|dialing|calling|region|state|city|product|item|sku|currency|language|source|bar|qr|post|invite) codes? |промо|купон|скидк|почтов|индекс|код (страны|города|региона|товара|валюты)/u;
  // Short numbers that are no codes.
  const COUNTED =
    / (day|month|year|hour|minute|birth\p{L}*|dob|age|quantity|qty|amount|count|guests|adults|children|phone|floor|apartment|house|день|месяц|год|час|минут\p{L}*|возраст|количество|кол|сумма|гост\p{L}*|телефон\p{L}*|этаж|дом|квартира) /u;

  // Presses that spend at once, even where the page made them a link.
  const CONFIRMS =
    / (confirm|submit|complete|finalize|finalise)( \p{L}+){0,2} (order|purchase|payment|booking|reservation|transfer) | confirm (and )?(pay|book|buy|order|send) | (send|wire) (money|funds|payment) | pay now | place order |(подтвердить|завершить) (\p{L}+ )?(заказ|оплат|покупк|брон|перевод|плат)/u;
  const PAYS =
    / (pay|payment|purchase|checkout|donate|transfer|refund|subscribe|buy|preorder) | (place|order|book|reserve|rent)( it| this)? now | place (your |the |an |my |a )?(order|bid) |^ order $|оплат|заплат|купить|заказать|перевести|пожертв|забронировать|пополнить|(оформить|сделать|разместить|отправить) (\p{L}+ )?(заказ|покупк|подписк|деньги|перевод)/u;

  // Which of the owner's own steps a field is that says all of `said`.
  // `fewDigits`: it takes a short number. `oneLine`: it is typed into as one
  // line, unlike a list or a text.
  const fieldSaying = ({ said, fewDigits, oneLine }) => {
    const text = said.map(words).join("|");
    if (PASSWORD.test(text)) return "password";
    if (CARD.test(text)) return "payment";
    if (SENT_CODE.test(text)) return "code";
    if (PUBLIC_CODE.test(text)) return null;
    if (oneLine && ANY_CODE.test(text)) return "code";
    return fewDigits && !COUNTED.test(text) ? "code" : null;
  };

  // Whether pressing something that says all of `said`, and is called `ids` in
  // the page's code, pays. A link to another page mostly pays for nothing yet.
  const pressPays = ({ said, ids, isLink }) =>
    [...said, ...ids].some((text) => CONFIRMS.test(words(text))) ||
    (!isLink && said.some((text) => PAYS.test(words(text))));

  // Everything an element says of itself, not only the name it goes by: the
  // two may differ.
  const saidBy = (element) => {
    const root = element.getRootNode();
    const labelledBy = (element.getAttribute("aria-labelledby") ?? "")
      .split(/\s+/)
      .map((id) => (id && root.getElementById?.(id)?.textContent) || "")
      .join(" ");
    const attributes = ["aria-label", "title", "placeholder", "alt"].map(
      (name) => element.getAttribute(name),
    );
    const labels = [...(element.labels ?? [])].map((each) => each.textContent);
    // What is typed in a field is not what the field says.
    const shown = isField(element)
      ? []
      : [
          isButtonInput(element) ? element.value : element.textContent,
          // This one tells words on two lines apart.
          element.innerText,
          ...[...element.querySelectorAll("img[alt]")].map((image) =>
            image.getAttribute("alt"),
          ),
        ];
    return [...attributes, labelledBy, ...labels, ...shown].filter(Boolean);
  };

  const idsOf = (element) =>
    [element.getAttribute("name"), element.getAttribute("id")].filter(Boolean);

  // Whether a field takes one to eight digits, as a code or a part of it does.
  const takesFewDigits = (element) => {
    if (!(element instanceof HTMLInputElement)) return false;
    const pattern = element.getAttribute("pattern") ?? "";
    const isNumber =
      ["tel", "number"].includes(element.type) ||
      element.inputMode === "numeric" ||
      /^\^?(\\d|\[0-9\])/.test(pattern);
    const longest =
      element.maxLength > 0
        ? element.maxLength
        : Number(pattern.match(/\{(?:\d+,)?(\d+)\}/)?.[1] ?? 0);
    return isNumber && longest >= 1 && longest <= 8;
  };

  // Which of the owner's own steps a field is, if any.
  const fieldSecret = (element) => {
    if (!isField(element)) return null;
    if (element.type === "password") return "password";
    return fieldSaying({
      said: [
        element.getAttribute("autocomplete") ?? "",
        ...idsOf(element),
        ...saidBy(element),
      ],
      fewDigits: takesFewDigits(element),
      oneLine: element instanceof HTMLInputElement,
    });
  };

  const formSecret = (form) => {
    for (const field of form?.elements ?? []) {
      const secret = isShown(field) ? fieldSecret(field) : null;
      if (secret) return secret;
    }
    return null;
  };

  const submits = (element) =>
    ["submit", "image"].includes(element.type) && element.form
      ? element.form
      : null;

  // Which of the owner's own steps using an element is, if any.
  const secretOf = (element) => {
    const used =
      element.closest("button, a, input, [role='button']") ?? element;
    const own = fieldSecret(used) ?? formSecret(submits(used));
    if (own) return own;
    if (isField(used)) return null;
    const href = used.getAttribute("href") ?? "";
    const isLink =
      used instanceof HTMLAnchorElement && /^(https?:|\/)/.test(href);
    const pays = pressPays({ said: saidBy(used), ids: idsOf(used), isLink });
    return pays ? "payment" : null;
  };

  // Every element, those in open shadow trees too.
  function* everything(root) {
    for (const element of root.querySelectorAll("*")) {
      yield element;
      if (element.shadowRoot) yield* everything(element.shadowRoot);
    }
  }

  const within = (inner, outer) => {
    let node = inner;
    while (node) {
      if (node === outer) return true;
      node = node.parentNode ?? node.host;
    }
    return false;
  };

  const USABLE = [
    "a[href]",
    "button",
    "input:not([type=hidden])",
    "select",
    "textarea",
    "summary",
    "[contenteditable]:not([contenteditable='false'])",
    ...[
      "button",
      "link",
      "tab",
      "menuitem",
      "checkbox",
      "radio",
      "switch",
      "combobox",
      "searchbox",
      "textbox",
      "option",
    ].map((role) => `[role='${role}']`),
  ].join(",");

  // What can be used on the page now, in its order.
  function* usable() {
    for (const element of everything(document)) {
      if (!element.matches(USABLE) || !isShown(element)) continue;
      if (element.disabled !== true) yield element;
    }
  }

  // The page's host, as `page_host` writes it.
  const host = () =>
    location.hostname
      .toLowerCase()
      .replace(/^\[|\]$/g, "")
      .replace(/\.$/, "");

  // The element a command names, or why it can't be used. One that says where
  // and what the element is was maybe approved by the owner as just that, so
  // it is used only while that is true.
  const find = () => {
    const isDescribed = command.name !== undefined;
    if (isDescribed && command.host !== host()) return { why: "elsewhere" };
    const isIt = (element) =>
      nameOf(element) === clean(command.name) &&
      roleOf(element) === command.role;
    if (command.ref !== undefined) {
      const known = world.refs.get(command.ref);
      const isSame =
        known?.element.isConnected && nameOf(known.element) === known.name;
      if (isSame) {
        return !isDescribed || isIt(known.element)
          ? { element: known.element }
          : { why: "mismatch" };
      }
      // The page was read again since, or drew itself anew: what was approved
      // may still be there under another ref. Not once the owner had the
      // browser, which leaves no refs until the page is read.
      if (isDescribed && clean(command.name) && world.refs.size > 0) {
        const alike = [...usable()].filter(isIt);
        if (alike.length === 1) return { element: alike[0] };
      }
      return { why: known ? "changed" : "missing" };
    }
    let element = null;
    try {
      element = document.querySelector(command.selector);
    } catch {
      return { why: "selector" };
    }
    if (!element) return { why: "missing" };
    return !isDescribed || isIt(element) ? { element } : { why: "mismatch" };
  };

  const operations = {
    // Only the patterns, on plain values: for the test beside this file.
    fieldSaying: () => fieldSaying(command),
    pressPays: () => pressPays(command),

    read() {
      operations.unmask();
      // Differs with every reading, so a ref of an older one, or of another
      // page, names nothing here.
      const reading = (Date.now() % 1679616).toString(36);
      const refs = new Map();
      const elements = [];
      for (const element of usable()) {
        if (elements.length >= command.max) break;
        const name = nameOf(element);
        const ref = `${reading}-${elements.length + 1}`;
        refs.set(ref, { element, name });
        const entry = { ref, role: roleOf(element), name };
        const secret = secretOf(element);
        if (secret) entry.owner = secret;
        if (element instanceof HTMLSelectElement) {
          entry.options = [...element.options]
            .slice(0, 15)
            .map((option) => clean(option.text).slice(0, 60));
        }
        if (["checkbox", "radio"].includes(element.type)) {
          entry.checked = element.checked;
        }
        elements.push(entry);
      }
      world.refs = refs;

      let from = document.body ?? document.documentElement;
      if (command.selector !== undefined) {
        const found = find();
        if (found.why) return { ok: false, why: found.why };
        from = found.element;
      }
      // An editable element's text is what was typed there.
      const text = fieldSecret(from) ? "" : (from?.innerText ?? "");
      return {
        ok: true,
        host: host(),
        title: clean(document.title),
        text: text.slice(0, command.maxText),
        elements,
      };
    },

    // Where to click, after scrolling it into view.
    locate() {
      operations.unmask();
      const { element, why } = find();
      if (!element) return { ok: false, why };
      const secret = secretOf(element);
      if (secret) return { ok: false, why: secret };
      element.scrollIntoView({
        block: "center",
        inline: "center",
        behavior: "instant",
      });
      const box = element.getBoundingClientRect();
      const x = Math.round(box.left + box.width / 2);
      const y = Math.round(box.top + box.height / 2);
      let hit = document.elementFromPoint(x, y);
      while (hit?.shadowRoot) {
        const deeper = hit.shadowRoot.elementFromPoint(x, y);
        if (!deeper || deeper === hit) break;
        hit = deeper;
      }
      if (!hit || !(within(hit, element) || within(element, hit))) {
        return { ok: false, why: "covered" };
      }
      return { ok: true, x, y };
    },

    // Put the cursor in a field with all it holds selected, or set a field that
    // can't be typed into. `typed` says whether the text is still to come.
    fill() {
      operations.unmask();
      const { element, why } = find();
      if (!element) return { ok: false, why };
      const secret = secretOf(element);
      if (secret) return { ok: false, why: secret };
      if (!isField(element) || element.readOnly || element.type === "file") {
        return { ok: false, why: "not_a_field" };
      }

      const announce = () => {
        element.dispatchEvent(new Event("input", { bubbles: true }));
        element.dispatchEvent(new Event("change", { bubbles: true }));
      };
      if (element instanceof HTMLSelectElement) {
        const wanted = clean(command.value);
        const option = [...element.options].find(
          (each) => each.value === command.value || clean(each.text) === wanted,
        );
        if (!option) return { ok: false, why: "no_option" };
        element.value = option.value;
        announce();
        return { ok: true, typed: false };
      }
      const picked = [
        "date",
        "time",
        "month",
        "week",
        "datetime-local",
        "color",
        "range",
      ];
      if (
        element instanceof HTMLInputElement &&
        picked.includes(element.type)
      ) {
        element.value = command.value;
        announce();
        return { ok: true, typed: false };
      }

      element.scrollIntoView({ block: "center", behavior: "instant" });
      element.focus();
      const active = element.getRootNode().activeElement;
      // The page may have moved the cursor to another field.
      if (active !== element) return { ok: false, why: "covered" };
      if (element.isContentEditable) {
        getSelection()?.selectAllChildren(element);
      } else {
        element.select();
      }
      return { ok: true, typed: true };
    },

    submit() {
      operations.unmask();
      let form = null;
      let pressed = null;
      if (command.ref === undefined && command.selector === undefined) {
        form =
          document.activeElement?.form ??
          (document.forms.length === 1 ? document.forms[0] : null);
      } else {
        const { element, why } = find();
        if (!element) return { ok: false, why };
        const secret = secretOf(element);
        if (secret) return { ok: false, why: secret };
        form =
          element instanceof HTMLFormElement
            ? element
            : (element.form ?? element.closest("form"));
        if (form && submits(element) === form) pressed = element;
      }
      if (!form) return { ok: false, why: "no_form" };
      const button = [...form.elements].find((each) => submits(each));
      const secret = formSecret(form) ?? (button ? secretOf(button) : null);
      if (secret) return { ok: false, why: secret };
      // The owner approves the element that is named. One of the form's fields
      // says nothing of what sending the form does; its button does.
      if (command.name !== undefined && button && !pressed) {
        return { ok: false, why: "name_button" };
      }
      // Answered first: the page may be gone once it is submitted.
      setTimeout(() => form.requestSubmit(pressed), 0);
      return { ok: true };
    },

    // Once the page has loaded, and a moment has passed for what follows.
    settled() {
      return new Promise((done) => {
        const calm = () => setTimeout(() => done({ ok: true }), 300);
        if (document.readyState === "complete") calm();
        else addEventListener("load", calm, { once: true });
      });
    },

    // Hide what is typed in the owner's fields while a picture is taken. Card
    // fields are often a frame of the payment service.
    mask() {
      operations.unmask();
      const frames =
        /card|payment|checkout|cvc|cvv|stripe|adyen|braintree|paypal/i;
      for (const element of everything(document)) {
        const hides =
          element instanceof HTMLIFrameElement
            ? frames.test(`${element.name} ${element.title} ${element.src}`)
            : fieldSecret(element) !== null;
        if (!hides) continue;
        world.masked.push([
          element,
          element.style.getPropertyValue("visibility"),
          element.style.getPropertyPriority("visibility"),
        ]);
        element.style.setProperty("visibility", "hidden", "important");
      }
      return { ok: true };
    },

    unmask() {
      for (const [element, value, priority] of world.masked) {
        element.style.setProperty("visibility", value, priority);
      }
      world.masked = [];
      return { ok: true };
    },

    // Whether the page holds something only the owner may know.
    holdsSecret() {
      for (const element of everything(document)) {
        if (fieldSecret(element) && element.value) {
          return { ok: true, holds: true };
        }
      }
      return { ok: true, holds: false };
    },

    // Seconds since somebody used the page. What was read of it before is not
    // what the agent will find.
    idle() {
      // A step that was cut short may have left the owner's fields hidden.
      operations.unmask();
      world.refs = new Map();
      if (world.usedAt === undefined) {
        world.usedAt = performance.now();
        for (const kind of ["pointerdown", "pointermove", "keydown", "wheel"]) {
          addEventListener(
            kind,
            () => {
              world.usedAt = performance.now();
            },
            { capture: true, passive: true },
          );
        }
      }
      return {
        ok: true,
        seconds: Math.floor((performance.now() - world.usedAt) / 1000),
      };
    },

    exportStorage() {
      const items = Object.fromEntries(Object.entries(localStorage));
      const size = JSON.stringify(items).length;
      return size > command.max
        ? { ok: false, why: "too_large" }
        : { ok: true, origin: location.origin, items };
    },

    restoreStorage() {
      if (location.origin !== command.origin) return { ok: false, why: "origin" };
      for (const [key, value] of Object.entries(command.items)) {
        localStorage.setItem(key, value);
      }
      return { ok: true };
    },
  };
  return operations[command.op]();
}
