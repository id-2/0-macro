import type { ExampleId } from '../catalog';
import type { ExampleContent } from './types';

export const EXAMPLES_EN: Record<ExampleId, ExampleContent> = {
  'project-with-tasks': {
    title: 'Project with tasks',
    summary:
      'A team prepares a customer webinar: a short brief and a task list with owners, dates, and statuses.',
    materials: [
      {
        kind: 'document',
        id: 'brief',
        title: 'Project brief',
        markdown: `### Goal
Show current customers three new features and collect questions for the product team.

### Result we expect
- 120 registrations and at least 60 people live.
- A recording and answers to every question within two days.

### Boundaries
- We show only what is already released.
- One speaker, 40 minutes, 15 minutes for questions.

### How we work
Every task has one owner and a date. We look at the list together on Mondays, and whoever is blocked says so in a comment on the task.`,
      },
      {
        kind: 'tasks',
        id: 'tasks',
        title: 'Task list',
        tasks: [
          {
            title: 'Agree on the topic and three features to show',
            status: 'done',
            owner: 'Product manager',
            due: 'Week 1',
          },
          {
            title: 'Open the registration page',
            status: 'done',
            owner: 'Marketer',
            due: 'Week 1',
          },
          {
            title: 'Write the script and prepare demo data',
            status: 'inProgress',
            owner: 'Speaker',
            due: 'Week 2',
          },
          {
            title: 'Send invitations to customers',
            status: 'inProgress',
            owner: 'Marketer',
            due: 'Week 2',
          },
          {
            title: 'Rehearse with sound and screen sharing',
            status: 'notStarted',
            owner: 'Speaker',
            due: 'Week 3',
          },
          {
            title: 'Publish the recording and answers',
            status: 'notStarted',
            owner: 'Support lead',
            due: 'Week 4',
          },
        ],
      },
    ],
  },
  'knowledge-base': {
    title: 'Team knowledge base',
    summary:
      'Answers the support team looks for most often: a contents page and two ready articles.',
    materials: [
      {
        kind: 'document',
        id: 'contents',
        title: 'Contents',
        markdown: `### For new colleagues
- How to get access to work tools
- Who to ask about what

### For support
- What to do when a customer cannot sign in
- How to describe a bug for developers

### Rules
- One article answers one question.
- The title is the question as people ask it.
- Every article has an owner who rereads it once a quarter.`,
      },
      {
        kind: 'document',
        id: 'sign-in',
        title: 'What to do when a customer cannot sign in',
        markdown: `**Short answer:** check the address, then the invitation, then the browser. Most cases end at the first two steps.

1. Ask which email address the customer uses and compare it with the one in the invitation.
2. Check that the invitation has not expired. If it has, send a new one.
3. Ask the customer to open the link in a private window.
4. If nothing helped, pass the case to the engineer on duty with the time of the attempt.

**Do not** ask the customer for a password or a code from an email.

*Owner: support lead. Checked: last month.*`,
      },
      {
        kind: 'document',
        id: 'bug-report',
        title: 'How to describe a bug for developers',
        markdown: `A good report lets a developer repeat the bug without asking questions.

- **What I did:** steps, one per line.
- **What I expected:** one sentence.
- **What happened:** one sentence and a screenshot.
- **Where:** browser or app, and the time.

> Example: opened a document from the link in an email, expected to see the text, saw an empty page. Browser on a laptop, 14:20.`,
      },
    ],
  },
  'agent-sessions-review': {
    title: 'Agent sessions review',
    summary:
      'A weekly look at what AI agents did for the team: results, where a person had to step in, and what to change.',
    materials: [
      {
        kind: 'document',
        id: 'review',
        title: 'Review of the week',
        markdown: `### In short
Out of 14 sessions, 10 ended with a finished result, 3 needed a correction, and 1 was stopped.

### Sessions

| Task for the agent | Result | What a person did |
| --- | --- | --- |
| Summarize customer calls | Finished | Checked two quotes |
| Collect a list of competitors' prices | Finished | Removed one outdated source |
| Rewrite the help article | Corrected | Returned the omitted step |
| Sort incoming requests | Stopped | The rules contradicted each other |

### What we learned
- Agents do best when the request names the source and the format of the answer.
- Sorting failed because two rules covered the same case. The rule comes first, then the agent.

### What we decided
Every request now has three lines: what is needed, where to take data, and how to tell that it is done.`,
      },
      {
        kind: 'tasks',
        id: 'follow-up',
        title: 'What to change',
        tasks: [
          {
            title: 'Rewrite the rules for sorting requests',
            status: 'inProgress',
            owner: 'Support lead',
            due: 'Tuesday',
          },
          {
            title: 'Save the call summary request as a skill',
            status: 'notStarted',
            owner: 'Analyst',
            due: 'Wednesday',
          },
          {
            title: 'Repeat the stopped session with the new rules',
            status: 'notStarted',
            owner: 'Analyst',
            due: 'Friday',
          },
        ],
      },
    ],
  },
  'project-plan': {
    title: 'Project plan',
    summary:
      'A plan for launching a help center: goal, stages, risks, and decisions on one or two pages.',
    materials: [
      {
        kind: 'document',
        id: 'plan',
        title: 'Plan: launch of the help center',
        markdown: `### Why
Support answers the same twenty questions every day. A help center should take over half of them.

### How we will know it worked
- Repeated questions drop from 40 to 20 a day.
- An answer is found in no more than two clicks.

### Stages

| Stage | Result | Time |
| --- | --- | --- |
| Preparation | List of 20 questions and their owners | Week 1 |
| Texts | 20 checked articles | Weeks 2 and 3 |
| Trial | 30 customers use the center, comments collected | Week 4 |
| Launch | Links in the product and in support emails | Week 5 |

### Not in this plan
Translations and video. We will return to them a month after the launch.`,
      },
      {
        kind: 'document',
        id: 'risks',
        title: 'Risks and decisions',
        markdown: `### Risks

| Risk | What we do | Who watches |
| --- | --- | --- |
| Articles go out of date | Each has an owner and a review date | Support lead |
| Texts are late | Start the trial with ten articles | Project manager |
| Customers do not find the center | Link from every support reply | Marketer |

### Decisions
- **Launch without video.** Text is faster to write and easier to update.
- **Support owns the articles.** They hear the questions first.

### Open question
Do we show the center to people without an account? The product manager answers by the end of week 1.`,
      },
    ],
  },
  handbook: {
    title: 'Company handbook',
    summary:
      'How the team works, in one place: working hours, communication, vacations, and the first week of a new colleague.',
    materials: [
      {
        kind: 'document',
        id: 'how-we-work',
        title: 'How we work',
        markdown: `### Time
Everyone is available from 11:00 to 16:00. The rest of the day each person plans on their own.

### Communication
- Urgent: a call.
- Needs an answer today: a message in the channel of the topic.
- Can wait: a comment on the document or task.

### Meetings
Every meeting has a question it must answer. No question, no meeting. The decision is written down on the same day.

### Vacation
Tell the team two weeks ahead, name who replaces you, and move or hand over your tasks.

### Decisions
The person who owns the task decides. If the decision is hard to undo, they first ask two colleagues.`,
      },
      {
        kind: 'document',
        id: 'first-week',
        title: 'First week of a new colleague',
        markdown: `**Day 1.** Access, a meeting with the team, and this handbook.

**Day 2.** Read the plan of the current project and ask three questions.

**Day 3.** Take a small task and finish it with a partner.

**Day 4.** Sit in on a call with a customer.

**Day 5.** Talk with the manager: what was clear, what was not, what to fix in this handbook.

### Who helps
The partner answers any question during the first month. There are no silly questions, only gaps in the handbook.`,
      },
    ],
  },
  'daily-brief': {
    title: 'Daily brief',
    summary:
      'A morning page prepared with AI: what matters today, what waits for an answer, and what changed overnight.',
    materials: [
      {
        kind: 'document',
        id: 'request',
        title: 'Request for AI',
        markdown: `Prepare a brief for my working day.

- Start with no more than three things that matter most today, and say why.
- Then list who is waiting for my answer and since when.
- Then what changed since yesterday evening in my projects.
- Give the source of every point: a task, an email, a meeting, or a document.
- If there is no data for a section, say so. Do not guess.
- Up to 200 words.`,
      },
      {
        kind: 'document',
        id: 'brief',
        title: 'Finished brief',
        markdown: `### Main things today
1. **Agree on the launch date of the help center.** Two teams wait for it. *Source: the task "Launch date".*
2. **Prepare for the 15:00 customer call.** They asked about access rights. *Source: calendar.*
3. **Check the draft of the price page.** Publication is tomorrow. *Source: document.*

### Waiting for you
- The designer, since yesterday: comments on the mockup.
- A partner, for two days: confirmation of the meeting.

### Changed since yesterday
- Three tasks of the project are finished, one is blocked by missing data.
- The Thursday meeting moved to 12:00.

### No data
Nothing arrived from the reports section, so it is not in the brief.`,
      },
    ],
  },
  'mail-brief': {
    title: 'Mail brief',
    summary:
      'Forty emails in one page: what needs an answer, what to know, and tasks that came by mail.',
    materials: [
      {
        kind: 'document',
        id: 'brief',
        title: 'Mail for the morning',
        markdown: `40 new emails: 4 need an answer, 6 are worth knowing about, 30 can wait.

### Need an answer

| From | About | By when |
| --- | --- | --- |
| Customer | Asks to move the training to next week | Today |
| Accountant | Needs the signed act | Today |
| Partner | Suggests two dates for a meeting | Tomorrow |
| Candidate | Asks about the format of the interview | Tomorrow |

### Worth knowing
- The contractor finished the work a day early.
- The hosting service plans maintenance on Saturday night.
- Four customers thanked us for the new report.

### Can wait
Newsletters, automatic notifications, and copies of other people's threads.`,
      },
      {
        kind: 'tasks',
        id: 'tasks',
        title: 'Tasks from mail',
        tasks: [
          {
            title: 'Offer the customer two new dates for the training',
            status: 'inProgress',
            owner: 'Account manager',
            due: 'Today',
          },
          {
            title: 'Sign the act and send it to the accountant',
            status: 'notStarted',
            owner: 'Director',
            due: 'Today',
          },
          {
            title: 'Warn the team about maintenance on Saturday',
            status: 'done',
            owner: 'Administrator',
            due: 'Today',
          },
        ],
      },
    ],
  },
  'reply-preparation': {
    title: 'Preparing a reply',
    summary:
      'From a difficult customer email to a calm answer: the email, facts to rely on, and a draft that a person checks and sends.',
    materials: [
      {
        kind: 'document',
        id: 'email',
        title: 'Customer email',
        markdown: `**Subject:** The report did not arrive again

> Hello! We were promised a weekly report every Monday. This is the second Monday without it, and I have a meeting with management in an hour. Please explain what is going on and when we will get the data.`,
      },
      {
        kind: 'document',
        id: 'facts',
        title: 'Facts for the answer',
        markdown: `- The report was prepared on time both weeks. *Source: the project task.*
- It went to the address of a colleague who left the customer's team. *Source: sent mail.*
- The current report is ready and can be sent right now. *Source: document.*

### What to include
1. Acknowledge the problem without excuses.
2. Send the report first, then explain.
3. Name what has changed so that it does not happen again.

### What not to promise
A new report format: there is no decision on it yet.`,
      },
      {
        kind: 'document',
        id: 'draft',
        title: 'Draft reply',
        markdown: `**Subject:** Re: The report did not arrive again

Hello!

You are right, the report should have reached you on both Mondays. The current report is attached, so you will have it for the meeting.

The reason: we sent it to a colleague who no longer works on your team. We have replaced the address with yours and checked the list of recipients. The next report will arrive on Monday by 10:00.

If you need the numbers for last week as a separate file, tell me and I will send them today.

*Before sending: check the attachment and the recipient's address.*`,
      },
    ],
  },
};
