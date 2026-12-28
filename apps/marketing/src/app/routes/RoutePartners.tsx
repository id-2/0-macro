import { A } from '@solidjs/router';
import type { Component } from 'solid-js';
import { HomeSectionRule } from '../components/sections/HomeSectionRule';
import { type FaqItem, SectionFaq } from '../components/sections/SectionFaq';
import { demoHref } from '../utils/utilCta';
import { setPageSeo } from '../utils/utilSeo';
import './posts-shell.css';
import './partners-hero.css';

const SUPPORT_EMAIL = 'support@rox.one';
const KICKOFF_URL =
  'https://rox.one/app/book/6de4003c-15e4-549f-b5a9-0e930bbf56e4/partnerships-program';

const partnerFaq: FaqItem[] = [
  {
    q: 'What does it cost to join?',
    a: (
      <>
        The Rox Partnership costs $100 a year mostly as a filter for serious
        candidates. Eligible applicants and open source contributors maybe have
        this fee waived.
      </>
    ),
  },
  {
    q: 'How much do I get paid for referrals?',
    a: (
      <>
        30% of first year revenue for every new paying user that you bring to
        us.
      </>
    ),
  },
  {
    q: 'How do I claim a referral?',
    a: (
      <>
        After you&apos;ve referred someone, submit the claim through the process
        we designate — email, a form, or a partner portal. You don&apos;t
        register deals in advance to lock them. Credit goes to the partner who
        made the referral.
      </>
    ),
  },
  {
    q: 'When do referral fees get paid?',
    a: (
      <>
        Quarterly. Generally within 45 days after the end of each calendar
        quarter. You&apos;ll need to give us payment details and a W-9, W-8, or
        equivalent tax form before the first payout.
      </>
    ),
  },
  {
    q: 'Can I white-label Rox?',
    a: (
      <>
        White-labeling is not currently supported in Rox. However, if you would
        like to join the wait list for a white-labeled version, please email{' '}
        <a href={`mailto:${SUPPORT_EMAIL}`}>{SUPPORT_EMAIL}</a>.
      </>
    ),
  },
  {
    q: 'What can I call myself?',
    a: (
      <>
        An &ldquo;Official Rox Partner,&rdquo; using the approved badges and
        brand kit. Official Rox Partners will gain exclusive product previews
        and event invites.
      </>
    ),
  },
  {
    q: 'Do partners get access to customer data?',
    a: (
      <>
        No. Program membership doesn&apos;t grant access to internal Rox
        customer data.
      </>
    ),
  },
  {
    q: 'Is our workspace data secure?',
    a: (
      <>
        Yes. Open source means the Rox application code is available to inspect.
        It does not make your workspace public. Data in your Rox account,
        including your team&apos;s email, documents, messages, and other
        workspace content, remains private and secure. For more information on
        security in Rox please visit our{' '}
        <a href="/docs/security" target="_blank" rel="noreferrer">
          docs page
        </a>
        .
      </>
    ),
  },
];

function PartnerCtaBar() {
  return (
    <div class="partners-actions">
      <a
        class="partners-action partners-action-primary"
        href={KICKOFF_URL}
        target="_blank"
        rel="noreferrer"
      >
        Book a kickoff call
      </a>
      <a
        class="partners-action partners-action-secondary"
        href="mailto:partner@rox.one"
      >
        Get in touch
      </a>
    </div>
  );
}

export const RoutePartners: Component = () => {
  setPageSeo({
    title: 'Rox Partner Program — Refer, Implement, and Build on Rox',
    description:
      'Join the Rox Partner Program: official partner status, a directory listing, demo and early access, and 30% of first-year subscription revenue on every qualified referral.',
    path: '/partners',
  });

  return (
    <>
      <style>{`
        @media (hover) {
          .partners-cta-bar .home-hero-cta:hover { transform: scale(1.02); }
          .partners-terms-link:hover { color: var(--c1); }
        }
        .partners-header-cta {
          display: flex;
          justify-content: flex-start;
          margin-top: 28px;
        }
        .posts-article-header .posts-title {
          font-family: display, Georgia, serif;
          font-size: clamp(22px, 2.8vw, 28px);
          font-weight: calc(370 + var(--cream-slab-weight-increase, 0));
          letter-spacing: -0.012em;
          line-height: 1.25;
          margin-left: 0;
          margin-right: 0;
          max-width: 25.2em;
          text-align: left;
          text-wrap: pretty;
        }
        .posts-article-header .partners-subtitle {
          color: var(--c4);
          font-family: Inter, system-ui, sans-serif;
          font-size: clamp(16px, 1.8vw, 18px);
          font-weight: 300;
          letter-spacing: -0.01em;
          line-height: 1.6;
          margin-left: 0;
          margin-right: 0;
          margin-top: 14px;
          margin-bottom: 0;
          max-width: 34em;
          text-align: left;
          text-wrap: pretty;
        }
        .posts-article-header .posts-lede {
          margin-top: 28px;
        }
        .partners-steps {
          color: var(--c4);
          font-family: Inter, system-ui, sans-serif;
          font-size: 17px;
          font-weight: 300;
          letter-spacing: -0.01em;
          line-height: 1.6;
          margin: 0 auto 40px;
          max-width: 680px;
          padding-left: 22px;
          text-align: left;
        }
        .partners-steps li {
          margin-bottom: 8px;
          padding-left: 6px;
        }
        .partners-steps a {
          color: var(--a0);
          text-decoration: none;
        }
        .partners-steps a:hover {
          color: var(--c1);
        }
        .post-body > .partners-audience-block {
          align-items: center;
          display: flex;
          flex-direction: column;
          margin: 0 0 24px;
          text-align: center;
          width: 100%;
        }
        .partners-audience-block .partners-audience {
          margin: 0 !important;
          max-width: none;
          text-align: center;
          width: 100%;
        }
        @media (max-width: 699px) {
          .partners-steps {
            font-size: 16px;
            margin-bottom: 32px;
            padding-left: 20px;
          }
        }
        .partners-faq {
          margin-top: 76px;
        }
        .partners-faq .faq__item:last-child > summary {
          padding-bottom: 34px;
        }
        @media (max-width: 699px) {
          .partners-faq .faq__item:last-child > summary {
            padding-bottom: 28px;
          }
        }
        .partners-faq > section {
          background-color: transparent !important;
          padding: 0 !important;
        }
        .partners-faq > section > div:last-child {
          max-width: none;
        }
        .posts-shell .partners-terms-link {
          color: color-mix(in srgb, var(--c4) 70%, transparent);
          font-family: body, system-ui, sans-serif;
          font-size: 14px;
          font-weight: 500;
        }
        .post-body strong {
          color: var(--a0);
          font-weight: 500;
        }
        .post-body h2::before,
        .post-body h3::before {
          content: none;
          display: none;
        }
      `}</style>

      <article class="posts-shell posts-article posts-article--with-footer partners-article">
        <header class="posts-article-header partners-hero">
          <div class="partners-hero-copy">
            <h1 class="posts-title">Build your business with Rox.</h1>
            <h2 class="partners-subtitle">
              Help clients adopt Rox. Earn on referrals and get early access to
              new features.
            </h2>
            <div class="partners-header-cta">
              <PartnerCtaBar />
            </div>
          </div>
        </header>

        <div class="post-body">
          <div class="partners-audience-block">
            <p class="posts-lede partners-audience">
              We partner with system integrators, consultants, agencies,
              developers, IT consultants, open source contributors, influencers,
              venture funds, accelerators, and incubators.
            </p>
          </div>

          <h2>Why become a Rox partner?</h2>
          <p>
            Rox combines docs, tasks, email, calendar, calls, messaging, CRM,
            and agents. Partners can help clients migrate their work, configure
            channel access, and use agents to edit documents and update customer
            records. The code is open source, so you can inspect and extend the
            product you recommend.
          </p>
          <p>
            As a Rox partner, you will receive <strong>30%</strong> of a
            referred new user&apos;s first-year subscription revenue. You will
            also gain access to product resources, new feature previews, partner
            events, and are able to call yourself an official Rox Partner.
          </p>

          <h2>Where partners come in.</h2>
          <p>
            System integrators, consultants, and agencies help clients set up
            Rox and bring their existing work into it. Email, documents, tasks,
            and customer records use one workspace, with shared navigation,
            search, and agent tools.
          </p>

          <h2>How to become a partner</h2>
          <ol class="partners-steps">
            <li>
              <span>
                Book a partner screening call with our team{' '}
                <a href={demoHref()} target="_blank" rel="noreferrer">
                  here
                </a>
                .
              </span>
            </li>
            <li>
              <span>Get approved as a partner.</span>
            </li>
            <li>
              <span>Roll out Rox to your clients.</span>
            </li>
          </ol>

          <div class="partners-faq">
            <SectionFaq items={partnerFaq} hideHeading />
          </div>
        </div>
      </article>

      <HomeSectionRule />
      <div class="posts-home-cta-wrap posts-shell">
        <section class="partners-closing-cta" aria-label="Become a partner">
          <div class="posts-home-cta-copy">
            <h2>Become a Rox partner.</h2>
          </div>
          <PartnerCtaBar />
          <A href="/partners/terms" class="partners-terms-link">
            Full partner program terms
          </A>
        </section>
      </div>
    </>
  );
};
