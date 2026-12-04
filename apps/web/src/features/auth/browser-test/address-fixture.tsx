import '../../../index.css';
import { createSignal, Show } from 'solid-js';
import { render } from 'solid-js/web';
import { AddressForm } from '../components/address-form';

function AddressFixture() {
  const [local, setLocal] = createSignal('');
  const [submitted, setSubmitted] = createSignal<string>();

  return (
    <main class="mx-auto w-full max-w-sm px-6 py-10">
      <AddressForm
        local={local()}
        sending={false}
        onLocalInput={setLocal}
        onSubmit={() => setSubmitted(local())}
        onBack={() => history.back()}
      />
      <Show when={submitted() !== undefined}>
        <output aria-label="Submitted username">{submitted()}</output>
      </Show>
    </main>
  );
}

render(() => <AddressFixture />, document.getElementById('root')!);
