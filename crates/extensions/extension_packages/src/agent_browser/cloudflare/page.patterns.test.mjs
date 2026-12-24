// What `page.mjs` leaves to the owner, as a table of what fields and buttons
// say. Run with `node --test` on this file; nothing else is needed.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const source = readFileSync(new URL("./page.mjs", import.meta.url), "utf8");
const page = (0, eval)(source);

const field = (said, more = {}) =>
  page({ op: "fieldSaying", said, fewDigits: false, oneLine: true, ...more });
const press = (text, more = {}) =>
  page({ op: "pressPays", said: [text], ids: [], isLink: false, ...more });

const FIELDS = {
  code: [
    ["Code"],
    ["code"],
    ["Enter code"],
    ["Enter the 6-digit code we sent"],
    ["app_otp"],
    ["otpCode"],
    ["smsOTP"],
    ["code1"],
    ["user-2fa"],
    ["one-time-code"],
    ["PIN"],
    ["pin_code"],
    ["Verification code"],
    ["Введите код"],
    ["Код из СМС"],
    ["Введите 6 цифр"],
    ["Одноразовый код"],
    // A hidden letter in the middle of the word.
    ["c\u200bode"],
    // Whatever else it is called, this one was sent.
    ["country", "one-time-code"],
  ],
  password: [
    ["Password"],
    ["current-password"],
    ["user_pass"],
    ["userPassword"],
    ["Пароль"],
  ],
  payment: [
    ["cc-number"],
    ["cardNumber"],
    ["card_expiry"],
    ["cvv2"],
    ["IBAN"],
    ["MM / YY"],
    ["Номер карты"],
  ],
  none: [
    ["Email"],
    ["Search"],
    ["promo_code"],
    ["code", "Promo code"],
    ["couponCode"],
    ["Coupon", "Enter code"],
    ["postal-code"],
    ["ZIP code"],
    ["Postcode"],
    ["countryCode"],
    ["Country code"],
    ["Промокод"],
    ["Почтовый индекс", "code"],
    ["Код страны"],
    ["Encoder"],
    ["Pineapple"],
    ["Passenger name"],
    ["Company"],
  ],
};

for (const [expected, table] of Object.entries(FIELDS)) {
  test(`fields: ${expected}`, () => {
    for (const said of table) {
      assert.equal(field(said) ?? "none", expected, said.join(" + "));
    }
  });
}

test("a short number is a code unless it counts something", () => {
  const short = (...said) => field(said, { fewDigits: true });
  assert.equal(short("digit-group"), "code");
  assert.equal(short(), "code");
  for (const said of ["Quantity", "birth_day", "Year", "zip", "Количество"]) {
    assert.equal(short(said), null, said);
  }
});

test("a list or a text is no place for a code", () => {
  assert.equal(field(["code"], { oneLine: false }), null);
  assert.equal(field(["app_otp"], { oneLine: false }), "code");
});

test("buttons that pay", () => {
  for (const text of [
    "Pay",
    "PayPal",
    "Pay $12.99",
    "Confirm order",
    "Confirm your order",
    "Submit order",
    "Complete order",
    "Place your order",
    "Order now",
    "ORDER",
    "Book now",
    "Confirm and book",
    "Confirm & pay",
    "Send money",
    "Buy",
    "Buy it now",
    "B\u200buy",
    "Заказать",
    "Подтвердить заказ",
    "Завершить покупку",
    "Оформить заказ",
    "Оплатить",
    "Купить",
    // However long it is.
    `${"By going on you accept the terms of this shop. ".repeat(10)}Pay now`,
  ]) {
    assert.equal(press(text), true, text);
  }
});

test("buttons that don't", () => {
  for (const text of [
    "Next",
    "Add to cart",
    "Search",
    "Order history",
    "Мои заказы",
    "Replay",
    "Buyer reviews",
    "Payload",
    "Bookmark",
    "Sign in",
    "",
  ]) {
    assert.equal(press(text), false, text);
  }
});

test("a link to a page pays only when it confirms", () => {
  assert.equal(press("Buy", { isLink: true }), false);
  assert.equal(press("Checkout", { isLink: true }), false);
  assert.equal(press("Confirm order", { isLink: true }), true);
  assert.equal(press("Pay now", { isLink: true }), true);
});

test("a harmless name does not hide what the page's code calls it", () => {
  assert.equal(press("Continue", { ids: ["place-order"] }), true);
  assert.equal(press("Continue", { ids: ["submitOrder"] }), true);
  assert.equal(press("Continue", { ids: ["checkout-next"] }), false);
});
