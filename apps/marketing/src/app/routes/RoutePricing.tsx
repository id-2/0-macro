import Play from '@icon/system/fill/play-fill.svg';
import ArrowRight from '@icon/system/regular/arrow-right.svg';
import { createSignal, type JSX, Show } from 'solid-js';
import { isServer } from 'solid-js/web';
import markDesyncPlaceholder from '../../assets/mark-desync-placeholder.jpg';
import { FeaturePageFaq } from '../../features/marketing/components/FeaturePage';
import { HomepageClosing } from '../../features/marketing/components/HomepageClosing';
import {
  PlanCards,
  PlanMatrix,
} from '../../features/marketing/components/pricing/PlanCatalogViews';
import { SavingsCalculator } from '../../features/marketing/components/pricing/SavingsCalculator';
import {
  ProductHero,
  ProductPage,
} from '../../features/marketing/components/product/ProductPage';
import {
  PLAN_CATALOG,
  PLAN_PRICES,
} from '../../features/marketing/core/plan-catalog';
import { APP_BASE_URL } from '../utils/utilBaseUrl';
import { demoHref, handleDemoClick } from '../utils/utilCta';
import { setPageSeo } from '../utils/utilSeo';
import './RoutePricing.css';

<<<<<<< HEAD
||||||| 969dd62ca1
type Plan = {
  key: 'free' | 'pro' | 'business' | 'max';
  name: string;
  /** Per seat per month, showing the annual rate for plans sold annually. */
  price: string;
  terms: string;
  note: string;
  service: 'Self-serve' | 'White-glove' | null;
  cta: string;
  event: string;
  features: readonly string[];
};

const plans: readonly Plan[] = [
  {
    key: 'free',
    name: 'Free',
    price: '$0',
    terms: 'per seat / month',
    note: 'Start here.',
    service: null,
    cta: 'Start for free',
    event: 'pricing_free_connect_google',
    features: [
      'Gemini 4 Hydrogen · Limited AI usage',
      '2 email accounts · 5 GB storage',
    ],
  },
  {
    key: 'pro',
    name: 'Pro',
    price: '$40',
    terms: 'per seat / month, billed monthly',
    note: '30 days free',
    service: 'Self-serve',
    cta: 'Try Pro',
    event: 'pricing_paid_connect_google',
    features: [
      'All AI models · Standard usage',
      'Unlimited email accounts · 100 GB storage',
      'Calls, recording, and transcription',
    ],
  },
  {
    key: 'business',
    name: 'Business',
    price: '$80',
    terms: 'per seat / month, billed annually · $90 monthly',
    note: '3× Pro usage',
    service: 'White-glove',
    cta: 'Get Business',
    event: 'pricing_business_connect_google',
    features: [
      'All AI models · 3× Pro usage · 3,000 active routines',
      'SSO/SAML, signed DPA, security and IT reviews',
      'Annual contracts, invoicing, and priority support',
    ],
  },
  {
    key: 'max',
    name: 'Max',
    price: '$200',
    terms: 'per seat / month, billed annually · $220 monthly',
    note: '10× Pro usage',
    service: 'White-glove',
    cta: 'Get Max',
    event: 'pricing_max_connect_google',
    features: [
      'All AI models · 10× Pro usage',
      'Unlimited email accounts · 1 TB storage',
      'Everything in Business',
    ],
  },
];

type CellValue = boolean | string;

const comparisonGroups: Array<{
  group: string;
  rows: Array<{
    label: string;
    free: CellValue;
    pro: CellValue;
    business: CellValue;
    max: CellValue;
  }>;
}> = [
  {
    group: 'AI and agents',
    rows: [
      {
        label: 'AI usage',
        free: 'Limited',
        pro: 'Standard',
        business: '3× Pro',
        max: '10× Pro',
      },
      {
        label: 'AI models',
        free: 'Gemini 4 Hydrogen',
        pro: 'All',
        business: 'All',
        max: 'All',
      },
      {
        label: 'Agents with workspace context',
        free: true,
        pro: true,
        business: true,
        max: true,
      },
      {
        label: 'Active routines',
        free: '10',
        pro: '1,000',
        business: '3,000',
        max: '10,000',
      },
    ],
  },
  {
    group: 'Workspace',
    rows: [
      {
        label: 'Connected email accounts',
        free: 'Up to 2',
        pro: 'Unlimited',
        business: 'Unlimited',
        max: 'Unlimited',
      },
      {
        label: 'Storage',
        free: '5 GB',
        pro: '100 GB',
        business: '500 GB',
        max: '1 TB',
      },
      {
        label: 'Calls, recording, and transcription',
        free: false,
        pro: true,
        business: true,
        max: true,
      },
    ],
  },
  {
    group: 'Branding and teams',
    rows: [
      {
        label: '"Sent with Macro" email footer',
        free: 'Added',
        pro: 'Removed',
        business: 'Removed',
        max: 'Removed',
      },
      {
        label: 'Team-level memory for your agents',
        free: true,
        pro: true,
        business: true,
        max: true,
      },
      {
        label: 'Subteams',
        free: false,
        pro: false,
        business: 'Coming soon',
        max: 'Coming soon',
      },
    ],
  },
  {
    group: 'Security and billing',
    rows: [
      {
        label: 'SSO/SAML',
        free: false,
        pro: false,
        business: true,
        max: true,
      },
      {
        label: 'Signed DPA',
        free: false,
        pro: false,
        business: true,
        max: true,
      },
      {
        label: 'Security and IT reviews',
        free: false,
        pro: false,
        business: true,
        max: true,
      },
      {
        label: 'Billing',
        free: '—',
        pro: 'Monthly',
        business: 'Annual or monthly',
        max: 'Annual or monthly',
      },
      {
        label: 'Annual contract, invoice, PO, net-30',
        free: false,
        pro: false,
        business: true,
        max: true,
      },
      {
        label: 'Onboarding',
        free: 'Self-serve',
        pro: 'Self-serve',
        business: 'White-glove',
        max: 'White-glove',
      },
      {
        label: 'Priority support',
        free: false,
        pro: false,
        business: true,
        max: true,
      },
    ],
  },
];

=======
type Plan = {
  key: 'free' | 'pro' | 'business' | 'max';
  name: string;
  /** Per seat per month, showing the annual rate for plans sold annually. */
  price: string;
  terms: string;
  note: string;
  service: 'Self-serve' | 'White-glove' | null;
  cta: string;
  event: string;
  features: readonly string[];
};

const plans: readonly Plan[] = [
  {
    key: 'free',
    name: 'Free',
    price: '$0',
    terms: 'per seat / month',
    note: 'Start here.',
    service: null,
    cta: 'Start for free',
    event: 'pricing_free_connect_google',
    features: [
      'Gemini 4 Hydrogen · Limited AI usage',
      '2 email accounts · 5 GB storage',
    ],
  },
  {
    key: 'pro',
    name: 'Pro',
    price: '$40',
    terms: 'per seat / month, billed monthly',
    note: '30 days free',
    service: 'Self-serve',
    cta: 'Try Pro',
    event: 'pricing_paid_connect_google',
    features: [
      'All AI models · Standard usage',
      'Unlimited email accounts · 100 GB storage',
      'Calls, recording, and transcription',
    ],
  },
  {
    key: 'business',
    name: 'Business',
    price: '$80',
    terms: 'per seat / month, billed annually · $90 monthly',
    note: '3× Pro usage',
    service: 'White-glove',
    cta: 'Get Business',
    event: 'pricing_business_connect_google',
    features: [
      'All AI models · 3× Pro usage · 3,000 active routines',
      'SSO/SAML, signed DPA, security and IT reviews',
      'Annual contracts, invoicing, and priority support',
    ],
  },
  {
    key: 'max',
    name: 'Max',
    price: '$200',
    terms: 'per seat / month, billed annually · $220 monthly',
    note: '10× Pro usage',
    service: 'White-glove',
    cta: 'Get Max',
    event: 'pricing_max_connect_google',
    features: [
      'All AI models · 10× Pro usage',
      'Unlimited email accounts · 1 TB storage',
      'Everything in Business',
    ],
  },
];

type CellValue = boolean | string;

const comparisonGroups: Array<{
  group: string;
  rows: Array<{
    label: string;
    free: CellValue;
    pro: CellValue;
    business: CellValue;
    max: CellValue;
  }>;
}> = [
  {
    group: 'AI and agents',
    rows: [
      {
        label: 'AI usage',
        free: 'Limited',
        pro: 'Standard',
        business: '3× Pro',
        max: '10× Pro',
      },
      {
        label: 'AI models',
        free: 'Gemini 4 Hydrogen',
        pro: 'All',
        business: 'All',
        max: 'All',
      },
      {
        label: 'Agents with workspace context',
        free: true,
        pro: true,
        business: true,
        max: true,
      },
      {
        label: 'Active routines',
        free: '10',
        pro: '1,000',
        business: '3,000',
        max: '10,000',
      },
    ],
  },
  {
    group: 'Workspace',
    rows: [
      {
        label: 'Connected email accounts',
        free: 'Up to 2',
        pro: 'Unlimited',
        business: 'Unlimited',
        max: 'Unlimited',
      },
      {
        label: 'Storage',
        free: '5 GB',
        pro: '100 GB',
        business: '500 GB',
        max: '1 TB',
      },
      {
        label: 'Calls, recording, and transcription',
        free: false,
        pro: true,
        business: true,
        max: true,
      },
    ],
  },
  {
    group: 'Teams',
    rows: [
      {
        label: 'Team-level memory for your agents',
        free: true,
        pro: true,
        business: true,
        max: true,
      },
      {
        label: 'Subteams',
        free: false,
        pro: false,
        business: 'Coming soon',
        max: 'Coming soon',
      },
    ],
  },
  {
    group: 'Security and billing',
    rows: [
      {
        label: 'SSO/SAML',
        free: false,
        pro: false,
        business: true,
        max: true,
      },
      {
        label: 'Signed DPA',
        free: false,
        pro: false,
        business: true,
        max: true,
      },
      {
        label: 'Security and IT reviews',
        free: false,
        pro: false,
        business: true,
        max: true,
      },
      {
        label: 'Billing',
        free: '—',
        pro: 'Monthly',
        business: 'Annual or monthly',
        max: 'Annual or monthly',
      },
      {
        label: 'Annual contract, invoice, PO, net-30',
        free: false,
        pro: false,
        business: true,
        max: true,
      },
      {
        label: 'Onboarding',
        free: 'Self-serve',
        pro: 'Self-serve',
        business: 'White-glove',
        max: 'White-glove',
      },
      {
        label: 'Priority support',
        free: false,
        pro: false,
        business: true,
        max: true,
      },
    ],
  },
];

>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
const faqItems: Array<{ q: string; a: JSX.Element; block?: boolean }> = [
  {
    q: "What's the main purpose of Rox?",
    a: (
      <>
        Rox combines email, chat, documents, tasks, calls, and agents. Read them
        in one inbox, search across the workspace, and use agents to edit
        documents, draft replies, and update tasks. Documents use CRDTs for live
        collaboration and offline sync.
      </>
    ),
  },
  {
    q: 'How does Rox compare to Notion?',
    a: (
      <>
        Rox is a replacement for Notion. Notion is built on markdown and
        databases; Rox has purpose-built modules for each job, plus native
        email, messaging, and file storage. You can still{' '}
        <a href="/docs/switch-to-macro#import-from-notion">
          import your Notion workspace
        </a>{' '}
        with the dedicated importer, or keep it connected through MCP. See our{' '}
        <a href="https://youtu.be/hyU1XYmxkYM" target="_blank" rel="noreferrer">
          comparison video
        </a>
        .
      </>
    ),
  },
  {
    q: 'How does Rox compare to Superhuman?',
    a: (
      <>
        Rox Mail uses familiar J / K / E shortcuts, combines your email accounts
        in one inbox, and shares that inbox with messages, @mentions, tasks, and
        agent responses. Agents can search indexed email, draft replies, and
        share threads with your team.
      </>
    ),
  },
  {
    q: 'How does Rox compare to Slack?',
    a: (
      <>
        Rox Chat shows replies inline and treats conversations as inbox items
        you can mark done. When you can share a document or email thread,
        @mentioning it in a channel grants access to that channel. Agents
        participate in channels and can read the referenced work.
      </>
    ),
  },
  {
    q: 'Does Rox have its own email or integrate with my email?',
    a: (
      <>
        Rox Mail is an email client, not an email server. We integrate with your
        existing Google Workspace or Gmail account. Outlook and custom IMAP/SMTP
        are a popular request and are coming soon.
      </>
    ),
  },
  {
    q: 'Can I self-host Rox?',
    block: true,
    a: (
      <>
        <p>
          Yes. Rox's source code is publicly available, and you're free to run
          it on your own infrastructure for personal use, for evaluation, or
          inside your team.
        </p>
        <p>
          For companies running Rox in production, we offer{' '}
          <strong>commercial self-hosting plans</strong>. They include:
        </p>
        <ul>
          <li>
            <strong>Priority security patches.</strong> You get security fixes
            early, before public disclosure, so your deployment is protected
            before a vulnerability is widely known.
          </li>
          <li>
            <strong>The latest releases first.</strong> You get new versions and
            patches as they ship, with guidance on upgrading safely.
          </li>
          <li>
            <strong>Commercial license terms.</strong> You can customize Rox,
            build on top of it, and give third parties access to your
            deployment, such as contractors, clients and partners you add to
            your workspace. You do this under a standard commercial agreement,
            with no open-source obligations attached to your changes.
          </li>
          <li>
            <strong>White-glove support.</strong> A dedicated team helps with
            deployment, configuration, upgrades and incidents, backed by an SLA.
          </li>
          <li>
            <strong>Procurement-ready paperwork.</strong> A contract, DPA and
            security documentation your legal and security teams already know
            how to review.
          </li>
        </ul>
        <p>
          <a
            href={demoHref()}
            onClick={() => handleDemoClick('pricing_faq_self_host')}
          >
            Talk to us about self-hosting →
          </a>
        </p>
      </>
    ),
  },
  {
    q: 'Is Rox fully open source? What is the license?',
    a: (
      <>
        Yes — fully open source, not "open core". As of May 31 2026 we moved
        from BSL to the AGPLv3, a copyleft license, meaning derivative works
        must also be open source. To build on Rox under a different (e.g.
        closed-source) license, contact{' '}
        <a href="mailto:licensing@rox.one">licensing@rox.one</a>.
      </>
    ),
  },
  {
    q: 'How do you make money if Rox is open source?',
    a: (
      <>
        From our hosted version, like any other SaaS or AI product, and from
        those who build on top of Rox and prefer a license other than the
        AGPLv3.
      </>
    ),
  },
  {
    q: 'How do teams work in Rox? Do I need a team?',
    a: (
      <>
        Rox works great solo or as a team, and pricing is the same either way.
        Teams share email, tasks, documents, and calls through workspace
        permissions. Agents can search and read the work you have access to, and
        use memory built from your workspace activity. Team subscriptions
        require a paid seat for every member, and each seat can be Pro,
        Business, or Max.
      </>
    ),
  },
  {
    q: 'What happens if I hit my AI usage limit?',
    a: (
      <>
        Every plan includes a monthly amount of AI usage. Free has a limited
        allowance for trying Macro, Pro covers standard everyday use, Business
        includes 3× Pro's usage, and Max includes 10× Pro's usage for heavy
        agent work. If you reach your limit, upgrade from billing settings to a
        larger plan. Paid plans can also continue with prepaid credits or usage
        billing, priced at provider list price plus 25%. Included usage resets
        every month, also on annual plans, and does not roll over; each team
        seat has its own allowance.
      </>
    ),
  },
  {
    q: 'How do credits and usage billing work?',
    a: (
      <>
        Open Settings → Billing to see included usage, its reset date, and your
        credit balance. Buy credits in $10, $25, $50, or $100 packs; they apply
        after included usage and never expire. Usage billing charges your card
        in $10 increments after included usage and credits, up to your chosen
        monthly limit. If a charge fails, update your payment method and
        re-enable usage billing. Team owners buy credits and manage usage
        billing for the team; members can view the balance.
      </>
    ),
  },
  {
    q: 'Can my team mix plans?',
    a: (
      <>
        Yes. Paid teams can mix Pro, Business, and Max seats; annual teams mix
        Business and Max, since Pro is billed monthly. Manage each member’s plan
        from the Seat plan menu in Settings → Team. Plan changes are prorated
        for the remaining billing period, and upgrades take effect immediately.
        Each seat has its own included AI allowance; unused allowance does not
        transfer between seats. Prepaid credits and usage billing are shared.
        Free teams can include unpaid members.
      </>
    ),
  },
  {
    q: 'What is the difference between Business and Max?',
    a: (
      <>
        Both are for larger teams and come with white-glove onboarding:
        SSO/SAML, a signed DPA, security and IT reviews, annual contracts with
        invoicing, and priority support. Business includes 3× Pro’s AI usage;
        Max includes 10× for heavy agent work. Both are{' '}
        {PLAN_PRICES.business.annual} and {PLAN_PRICES.max.annual} per seat per
        month billed annually, or {PLAN_PRICES.business.monthly} and{' '}
        {PLAN_PRICES.max.monthly} billed monthly. Pro is self-serve and billed
        monthly. To set up SSO or a contract,{' '}
        <a
          href={demoHref()}
          onClick={() => handleDemoClick('pricing_faq_sales')}
        >
          talk to our team
        </a>
        .
      </>
    ),
  },
  {
    q: 'How do I manage or cancel my subscription?',
    a: (
      <>
        In Settings → Billing, choose Manage to open the Stripe billing portal.
        You can update your payment method, download invoices, or cancel your
        subscription. After cancellation, your plan stays active until the end
        of the billing period. You can also change your own plan from billing
        settings; on a team, this changes only your seat.
      </>
    ),
  },
  {
    q: 'How do you use my data?',
    a: (
      <>
        Workspace access follows your sharing permissions. For details on data
        collection, processing, retention, and AI handling, see our{' '}
        <a href="/privacy">privacy policy</a> and{' '}
        <a href="/terms">terms of service</a> for full details.
      </>
    ),
  },
  {
    q: 'Have you raised venture capital?',
    a: (
      <>
        Yes — about $30M led by a16z, with participation from BoxGroup, 3kVC,
        and others.
      </>
    ),
  },
];

function CustomerStory() {
  let video!: HTMLVideoElement;
  const [playing, setPlaying] = createSignal(false);
  const local =
    !isServer && ['localhost', '127.0.0.1'].includes(window.location.hostname);
  const videoUrl = local
    ? '/video/desync.mp4'
    : new URL('/video/desync.mp4', APP_BASE_URL).toString();
  const play = () =>
    video
      .play()
      .then(() => setPlaying(true))
      .catch(() => setPlaying(false));
  return (
    <section class="pricing-customer" aria-label="Desync customer story">
      <div>
        <p class="pricing-section-label">Desync runs on Rox</p>
        <blockquote>
          “Rox did not help us get organized. Rox <em>is why</em> we are
          organized.”
        </blockquote>
        <p class="pricing-customer-name">
          Mark Evgenev
          <br />
          <span>Founder/CEO, Desync</span>
        </p>
      </div>
      <div class="pricing-customer-video">
        <video
          ref={video}
          src={videoUrl}
          poster={markDesyncPlaceholder}
          preload="none"
          playsinline
          controls={playing()}
          onEnded={() => setPlaying(false)}
          onError={() => setPlaying(false)}
        />
        <Show when={!playing()}>
          <button
            type="button"
            onClick={play}
            aria-label="Play Desync customer story"
          >
            <Play aria-hidden="true" />
            <span>Watch their story</span>
          </button>
        </Show>
      </div>
    </section>
  );
}

export function RoutePricing() {
  setPageSeo({
    title: 'Pricing — Rox',
    description: `Start free. Pro is ${PLAN_PRICES.pro.monthly} per seat per month, self-serve. Business is ${PLAN_PRICES.business.annual} per seat per month billed annually with 3× Pro usage, SSO/SAML, and a signed DPA. Max is ${PLAN_PRICES.max.annual} per seat per month billed annually with 10× Pro usage.`,
    path: '/pricing',
  });
  return (
    <ProductPage auraAccent="#b0b0b8">
      <div class="pricing-page">
        <ProductHero
          product="Pricing"
          title="A plan for every team."
          description="Start free. Pro is self-serve; Business and Max add more AI, security reviews, and white-glove onboarding for larger teams."
        />
        <section class="pricing-plan-list" aria-label="Choose a plan">
          <PlanCards catalog={PLAN_CATALOG} />
          <p class="pricing-included">
            Email, chat, docs, tasks, and agents on every plan.
          </p>
          <PlanMatrix catalog={PLAN_CATALOG} />
          <p class="pricing-open-source">
            Paid plans support Macro’s{' '}
            <a href="https://github.com/macro-inc/macro">
              open-source development
            </a>
            .
          </p>
        </section>
        <section
          class="pricing-calculator-section"
          id="savings"
          aria-labelledby="pricing-savings-title"
        >
          <header>
            <h2 id="pricing-savings-title">Compare your costs.</h2>
            <p>Choose the tools your team pays for and the seats you need.</p>
          </header>
          <SavingsCalculator />
          <a class="pricing-text-link" href="/replace-apps">
            See the apps Rox replaces <ArrowRight aria-hidden="true" />
          </a>
        </section>
        <CustomerStory />
        <FeaturePageFaq
          id="pricing-questions"
          title="Questions about pricing"
          items={faqItems}
        />
      </div>
      <HomepageClosing />
    </ProductPage>
  );
}
