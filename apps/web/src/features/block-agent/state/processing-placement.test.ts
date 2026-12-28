import { expect, it } from 'vitest';
import { placementRecipients } from './processing-placement';

it('names the providers that receive a Rox cloud conversation', () => {
  expect(
    placementRecipients(
      'Runs in Rox cloud on rox/rox-r1-max. Also read by Gemini 4 (summary), a routing classifier. Sent to: rox, google, routing_classifier. History is kept in the Rox session log.'
    )
  ).toBe('rox, google');
});

it("leaves another runtime's description alone", () => {
  expect(placementRecipients('Runs on your computer.')).toBeUndefined();
});
