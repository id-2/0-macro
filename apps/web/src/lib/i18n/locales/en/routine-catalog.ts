// The scheduler's catalog routines (`routine_program/src/catalog.rs`), by the
// key each has there. English shows the server's own text; these are the
// source other languages translate, and `localizeCatalogEntry` reads them.
export default {
  inbox_title: 'Sort my inbox',
  inbox_description: 'AI labels new email by topic',
  inbox_action: 'Label with AI',
  inbox_instructions:
    'Label this email by topic with one of my existing labels. Leave it alone if none fits.',
  inbox_stepTitle: 'Label by topic',
  inbox_stepSummary:
    'Asks AI which of your labels fits each new email and adds it.',
  inbox_stepSentence:
    'Label each new email with the one of your labels that fits it best.',
  triage_title: 'Triage new tasks',
  triage_description: 'AI sets each new task’s priority',
  triage_action: 'Set priority with AI',
  triage_instructions:
    'Set this task’s priority to Urgent, High, Medium or Low from what it says.',
  triage_stepTitle: 'Set the priority',
  triage_stepSummary: 'Asks AI which priority fits each new task and sets it.',
  triage_stepSentence:
    "Set each new task's priority to the one that fits what it says.",
  brief_title: 'Morning brief',
  brief_description: 'Weekdays at 9, sum up my day',
  brief_action: 'Ask AI',
  brief_instructions:
    'Brief me on my day in a form I can read in two minutes. Rank by consequence, not by arrival: the one thing I cannot drop goes first. Cover what came in overnight that needs me, today’s meetings and what to prepare, tasks due today or overdue, and what I am waiting on from others. Leave out what I have already dealt with. Link each item. On a quiet day, say so in a line.',
  updates_title: 'Share updates',
  updates_description: 'Post finished tasks to a channel',
  updates_action: 'Post in a channel',
  updates_instructions:
    'Post “Done:” and this task’s name in the updates channel.',
  updates_stepTitle: 'Post the update',
  updates_stepSummary: "Posts the completed task's name in the channel picked.",
  updates_stepSentence: "Post “Done:” and the task's name in {channel}.",
  updates_knob_channel: 'Channel to post in',
  stuck_title: 'Chase stuck tasks',
  stuck_description: 'Fridays, list what’s stalled',
  stuck_action: 'Ask AI',
  stuck_instructions:
    'List my tasks that have been in progress or in review for more than a week, oldest first, with a suggested next step for each.',
  email_tags_title: 'Tag new email',
  email_tags_description: 'AI tags new email Reply, Followup, Action or FYI',
  email_tags_action: 'Tag with AI',
  email_tags_instructions:
    'Tag the email that just arrived with exactly one of my personal tags: Reply if the sender is waiting on a response, Followup to follow up later or wait on someone else, Action if it asks for work that is not a reply, FYI if there is nothing to do. Leave every other tag as it is. Do not send, archive, delete, or reply to the email.',
  email_tags_stepTitle: 'Tag by what it needs',
  email_tags_stepSummary:
    'Asks AI whether each new email needs a reply, a follow-up, other work, or nothing, and adds that personal tag.',
  email_tags_stepSentence:
    'Tag each new email {replyTag}, {followupTag}, {actionTag} or {fyiTag}, whichever fits.',
  email_tags_knob_replyTag: 'Tag for email waiting on a reply',
  email_tags_knob_followupTag: 'Tag for email to follow up on',
  email_tags_knob_actionTag: 'Tag for email asking for work',
  email_tags_knob_fyiTag: 'Tag for email with nothing to do',
  document_tags_title: 'Tag new documents',
  document_tags_description: 'AI tags new documents by topic',
  document_tags_action: 'Tag with AI',
  document_tags_instructions:
    'Tag this new document with the one of my existing personal tags that fits its topic best. Leave it alone if none fits.',
  document_tags_stepTitle: 'Tag by topic',
  document_tags_stepSummary:
    'Asks AI which of your personal tags fits each new document and adds it.',
  document_tags_stepSentence:
    'Tag each new document with the one of your personal tags that fits it best.',
  call_tasks_title: 'Tasks from my calls',
  call_tasks_description: 'After a call, make tasks for what I agreed to do',
  call_tasks_action: 'Ask AI',
  call_tasks_instructions:
    'Read this call’s transcript and make a task, assigned to me, for each thing I agreed to do, with a short description and a due date if one was said. Make no task for what others agreed to do.',
  pipeline_title: 'Weekly pipeline review',
  pipeline_description: 'Mondays, list deals that need a next step',
  pipeline_action: 'Ask AI',
  pipeline_instructions:
    'Review my CRM pipeline. List the deals and companies with no email, call or note in the last two weeks, most valuable first, with a suggested next step for each. Link each one.',
  mentions_title: 'Catch up on mentions',
  mentions_description: 'Weekdays at 5, sum up where I was mentioned',
  mentions_action: 'Ask AI',
  mentions_instructions:
    'Find today’s channel messages that mention me. For each, say in a line what it needs from me, if anything, and link it. Put the ones waiting on me first.',
  pull_requests_title: 'Sum up new pull requests',
  pull_requests_description:
    'AI sums up each pull request opened in a repository',
  pull_requests_action: 'Ask AI',
  pull_requests_instructions:
    'Sum up the pull request that was just opened: what it changes, why, and what a reviewer should look at first. Keep it short and link the pull request.',
  agent_digest_title: 'Weekly agent digest',
  agent_digest_description: 'Fridays, sum up what my agents did',
  agent_digest_action: 'Ask AI',
  agent_digest_instructions:
    'Sum up what my agent sessions did this week: what each finished, what failed, and what is waiting on my answer. Link each session.',
  task_routing_title: 'Route new tasks',
  task_routing_description:
    'AI adds context to each new task and suggests an owner',
  task_routing_action: 'Ask AI',
  task_routing_instructions:
    'Read this new task. Find related tasks, documents and messages, and link the useful ones in a comment on the task. If it has no assignee, say in the comment who looks like the right owner and why; do not assign it. If it duplicates an open task, say which one. Add nothing if the task is already clear and owned.',
  project_hygiene_title: 'Project check-up',
  project_hygiene_description:
    'Mondays, flag projects missing owners, dates or updates',
  project_hygiene_action: 'Ask AI',
  project_hygiene_instructions:
    'Review the active projects I own or work in. Skip finished and archived ones. For each, list what needs fixing: no owner, no due date or one that has passed, tasks overdue, nothing updated in two weeks, or a status that disagrees with recent work. Lead with the projects in the worst shape and link each item. Say so in one line if everything is in order.',
  weekly_wrap_title: 'Weekly wrap',
  weekly_wrap_description: 'Fridays, sum up what got done this week',
  weekly_wrap_action: 'Ask AI',
  weekly_wrap_instructions:
    'Sum up this week, from Monday 00:00 to now. Count only work finished in that window: tasks completed, documents finished, decisions made in channels and calls. Leave out tasks that were only updated, and cancelled or duplicate ones. Group by project, lead with the three results that matter most, and link each item.',
  project_update_title: 'Draft project updates',
  project_update_description:
    'Fridays, draft a status update for each project I lead',
  project_update_action: 'Ask AI',
  project_update_instructions:
    'For each active project I lead, draft a short weekly update as a document: what moved, what changed in scope or dates, and what is drifting from the plan. Use only what the project’s tasks, documents and messages show; do not infer progress. Keep each one short enough to share with the whole team. Leave them for me to review; do not post or share them.',
  date_changes_title: 'Explain date changes',
  date_changes_description: 'When a due date moves, say what it affects',
  date_changes_action: 'Ask AI',
  date_changes_instructions:
    'This task’s due date just changed. Add a comment saying what moved and by how much, which tasks and people depend on it, and who needs to act. If the project has a plan document, say which part of it is now out of date; do not edit it.',
  prd_tasks_title: 'Tasks from a spec',
  prd_tasks_description: 'Turn a new spec into tasks',
  prd_tasks_action: 'Ask AI',
  prd_tasks_instructions:
    'Read this document and make the tasks needed to deliver it, assigned to me, each well scoped, with enough context to stand alone and a link back to the document. Order them as the plan does. Where the document is ambiguous, say so in the task instead of filling the gap. Make no tasks if it is not a plan for work.',
  recurring_task_title: 'Repeat a task',
  recurring_task_description: 'Mondays, make the same task again',
  recurring_task_action: 'Make a task',
  recurring_task_instructions:
    'Make a task named “Weekly review”, assigned to me, due this Friday.',
  recurring_task_stepTitle: 'Make the task',
  recurring_task_stepSummary:
    'Makes the task again, assigned to you, due a set number of days later.',
  recurring_task_stepSentence:
    'Make a task named {name}, due {dueInDays} days later.',
  recurring_task_knob_name: 'Task name',
  recurring_task_knob_dueInDays: "Days until it's due",
  team_progress_title: 'Team progress',
  team_progress_description: 'Weekdays at 4, what shipped and what’s blocked',
  team_progress_action: 'Ask AI',
  team_progress_instructions:
    'Sum up my team’s work since yesterday’s run: tasks completed, tasks in progress, and tasks blocked or stalled. If GitHub is connected, include pull requests merged and waiting on review. Group by person, put what is waiting on a decision from me first, and link each item. This is the team’s work, not my own to-do list.',
  blockers_title: 'Morning blocker check',
  blockers_description: 'Weekdays at 9, list what’s blocking the team',
  blockers_action: 'Ask AI',
  blockers_instructions:
    'Read the launch channel since the last weekday and the open tasks of the people in it. List what each person is blocked on, grouped by owner, most severe first, with a link to where they said it. Draft a follow-up question for anyone whose status is unclear; do not send it.',
  reply_drafts_title: 'Draft my replies',
  reply_drafts_description: 'AI drafts a reply to email that’s waiting on me',
  reply_drafts_action: 'Draft with AI',
  reply_drafts_instructions:
    'Draft a reply to this email’s sender in my voice, using the thread. Keep it as short as my own replies are. Where you need a fact you don’t have, leave a clear gap for me. Leave it as a draft; never send it. Do nothing if the thread already holds a draft.',
  reply_drafts_stepTitle: 'Draft the reply',
  reply_drafts_stepSummary:
    'Asks AI whether a new email is waiting on your reply, and writes a draft reply from the thread.',
  reply_drafts_stepSentence: 'When {?needsReply}, draft a reply. {style}',
  reply_drafts_knob_needsReply: 'the sender is waiting on a reply from me',
  reply_drafts_knob_style: 'How replies should read',
  archive_noise_title: 'Archive the noise',
  archive_noise_description:
    'AI archives newsletters and notifications I don’t act on',
  archive_noise_action: 'Archive with AI',
  archive_noise_instructions:
    'Archive this email’s thread, unless I have written in it. If there is any chance it needs me, such as a receipt, a bill, a security alert, a request for my review or approval, or a message from a person, leave it where it is.',
  archive_noise_stepTitle: 'Archive the noise',
  archive_noise_stepSummary:
    'Asks AI whether each new email is noise, and archives its thread when it is sure enough. It leaves threads you have written in.',
  archive_noise_stepSentence:
    'Archive the thread of each new email when {?isNoise}, if AI is at least {certainty}% sure.',
  archive_noise_knob_isNoise: "it's a newsletter, promotion or notification",
  archive_noise_knob_certainty: 'How sure AI must be (percent)',
  cold_outreach_title: 'Decline cold outreach',
  cold_outreach_description:
    'AI drafts a polite no to unsolicited sales and recruiting email',
  cold_outreach_action: 'Draft with AI',
  cold_outreach_instructions:
    'Draft a short, polite decline to this email in my voice. Leave it as a draft; never send it. Do nothing if I have already answered in this thread or it already holds a draft.',
  cold_outreach_stepTitle: 'Draft a decline',
  cold_outreach_stepSummary:
    'Asks AI whether a new email is cold outreach, and drafts your decline as a reply. It skips threads you have answered and threads that hold a draft.',
  cold_outreach_stepSentence:
    'When {?isColdOutreach}, draft a reply that says: {reply}',
  cold_outreach_knob_isColdOutreach:
    "it's unsolicited sales or recruiting outreach",
  cold_outreach_knob_reply: 'What the decline says',
  email_tasks_title: 'Tasks from my email',
  email_tasks_description:
    'AI makes a task for email that asks me to do something',
  email_tasks_action: 'Make a task with AI',
  email_tasks_instructions:
    'Make a task, assigned to me and not shared with my team, for what this email asks: the email’s subject as its name, with the sender, a link to the email and its text in the description. If a task with that name already exists, do nothing. Leave the email as it is.',
  email_tasks_stepTitle: 'Make a task',
  email_tasks_stepSummary:
    'Asks AI whether each new email asks you for work, and makes a private task that links to it, one per conversation.',
  email_tasks_stepSentence:
    'Make a task for each new email when {?asksForWork}.',
  email_tasks_knob_asksForWork: 'it asks me to do something other than reply',
  needs_reply_title: 'What needs a reply',
  needs_reply_description: 'Weekdays at 8:30, list who’s waiting on me',
  needs_reply_action: 'Ask AI',
  needs_reply_instructions:
    'Look over the last week of my email and channel messages. List only the threads waiting on a reply from me: someone asked me something, or I said I’d get back to them. Skip newsletters, notifications, and threads where I wrote last or someone else owns the next step. Give each a one-line reason and a link, longest-waiting first. Say so in one line if nothing is waiting.',
  end_of_day_title: 'End-of-day sweep',
  end_of_day_description: 'Weekdays at 4:30, what can’t wait until tomorrow',
  end_of_day_action: 'Ask AI',
  end_of_day_instructions:
    'Scan today’s email and channel messages for what cannot wait until tomorrow, in three groups: approvals or decisions where someone is blocked on me, replies I owe someone who is waiting, and things I promised that are due today or first thing tomorrow. Hold a high bar: leave out anything that can wait. Link each item. Say so in one line if nothing needs me.',
  delegated_title: 'Chase what I delegated',
  delegated_description: 'Mondays, list what I handed off that went quiet',
  delegated_action: 'Ask AI',
  delegated_instructions:
    'Scan my sent email, channel messages and call transcripts from the last three weeks for things I asked someone to do. List the ones that have gone quiet: no reply, nothing delivered, or past the date I gave. Show who owns each and how long it has waited. Draft a short, friendly nudge to each owner in my voice and leave it as a draft. Leave out what is done, and what is waiting on me.',
  promises_title: 'Promises I made',
  promises_description: 'Thursdays, list what I said I’d do and haven’t',
  promises_action: 'Ask AI',
  promises_instructions:
    'Scan this week’s sent email, channel messages and call transcripts for promises I made, such as “I’ll send”, “I’ll intro you”, “I’ll get back to you”. Check my sent mail and calendar for evidence each was done, and list only the ones still open: who I owe, what I promised, and when. Group by person or company. Keep to clear commitments, not passing remarks. Do not draft or send anything.',
  newsletters_title: 'Newsletter digest',
  newsletters_description: 'Fridays, sum up this week’s newsletters',
  newsletters_action: 'Ask AI',
  newsletters_instructions:
    'Sum up the newsletters I received this week: for each, the two or three points worth knowing, with a link to the email. Put the ones closest to my work first, and leave out promotions.',
  reconnect_title: 'Reconnect with contacts',
  reconnect_description: 'Monthly, list people I’ve lost touch with',
  reconnect_action: 'Ask AI',
  reconnect_instructions:
    'Find the people I used to email or meet regularly and have not been in touch with for two months or more. List the ten who matter most to my work, with when we last spoke, what it was about, and a reason to write now. Do not draft or send anything.',
  meeting_brief_title: "Brief me on today's meetings",
  meeting_brief_description:
    'Weekdays at 8, who I’m meeting and what we said last time',
  meeting_brief_action: 'Ask AI',
  meeting_brief_instructions:
    'For each meeting on my calendar today with someone outside my company, write a short brief. Lead with the one thing I should say or ask. Then who is in the room, my email and call history with them, what we promised each other last time with open items first, and anything in the CRM about their company. For people and companies I have no history with, search the web for their role and recent company news, and cite each page. Skip internal meetings; tell them apart by the attendees’ email domains.',
  one_on_one_prep_title: 'Prep for my 1:1s',
  one_on_one_prep_description: 'Weekdays at 8, a prep note for each 1:1 today',
  one_on_one_prep_action: 'Ask AI',
  one_on_one_prep_instructions:
    'For each 1:1 on my calendar today, write a short prep document: what was left open at our last 1:1, what they have emailed or messaged me about since, what they are waiting on from me, and what I am waiting on from them. Leave room for my own points. Keep it skimmable. It is for me only; do not share it. Write nothing on a day with no 1:1s.',
  meeting_agenda_title: 'Agenda for the team meeting',
  meeting_agenda_description:
    'Thursdays, draft the agenda from the last two weeks',
  meeting_agenda_action: 'Ask AI',
  meeting_agenda_instructions:
    'Draft the agenda for my team’s next meeting as a document. Review the last two weeks of the team’s channel, tasks and project updates, and write three sections: Open questions, Decisions to make, and Next steps. Summarize under each heading and link the messages and tasks it comes from. Keep to what the team should talk about live.',
  week_ahead_title: 'Plan my week',
  week_ahead_description: 'Sundays at 6, draft the week ahead',
  week_ahead_action: 'Ask AI',
  week_ahead_instructions:
    'Draft my plan for the coming week as a document. Lead with the three to five things that matter most, chosen by what blocks other people, what is due soonest, and what belongs to my most important projects, with a line of reasoning for each. Then this week’s meetings worth preparing for, what rolled over from last week, and anything assigned to me that looks stale. It is a draft for me to edit.',
  focus_time_title: 'Protect focus time',
  focus_time_description: 'Mondays, find focus blocks and meetings to skip',
  focus_time_action: 'Ask AI',
  focus_time_instructions:
    'Look at my calendar for this week. Find at least one free block of 90 minutes or more on a working day and tell me when it is. If there is none, list the meetings I could skip to make one, least important first, each with a short polite note declining it. Do not decline anything or change my calendar.',
  call_followups_title: 'Follow-ups after my calls',
  call_followups_description: 'After a call, draft the follow-up email I owe',
  call_followups_action: 'Draft with AI',
  call_followups_instructions:
    'Read this call’s transcript. If I said I would follow up, draft one email in my voice to the other people on the call: what we agreed, what I will do and by when, and what I need from them, quoting numbers and dates exactly as said. Leave it as a draft; never send. Draft nothing if I promised no follow-up.',
  call_followups_stepTitle: 'Draft the follow-up',
  call_followups_stepSummary:
    'Reads the call’s transcript and, when you owe a follow-up, drafts one email addressed to the others who joined with a Macro account.',
  call_followups_stepSentence:
    'After a call, when {?needsFollowup}, draft one follow-up email to the others on it. {style}',
  call_followups_knob_needsFollowup: "I said I'd follow up or send something",
  call_followups_knob_style: 'How the email should read',
  call_recap_title: 'Recap my calls',
  call_recap_description: 'After a call, who owns what',
  call_recap_action: 'Write with AI',
  call_recap_instructions:
    'Read this call’s transcript and write a short recap document: what was decided, what is still open, and each action item with its owner and its due date if one was said. Flag anything the transcript left unclear instead of guessing. Keep it to decisions and commitments, not a play-by-play. Do not share it.',
  call_recap_stepTitle: 'Write the recap',
  call_recap_stepSummary:
    "Reads the call's transcript and writes a document with what was decided, what is open and who does what.",
  call_recap_stepSentence:
    'After each call, write a recap document: what was decided, what is still open, and who does what.',
  decision_log_title: 'Keep a decision log',
  decision_log_description: 'After a call, add its decisions to the log',
  decision_log_action: 'Write with AI',
  decision_log_instructions:
    'Add this call’s decisions to my document named “Decision log”, newest at the top, each with the date, the call, the decision, its owner and any due date. Create the document if I have none. Add nothing if nothing was decided.',
  decision_log_stepTitle: 'Log the decisions',
  decision_log_stepSummary:
    "Reads the call's transcript and adds its decisions to the top of your decision log, making the log if there is none.",
  decision_log_stepSentence:
    'After each call, add its decisions to the top of {log}.',
  decision_log_knob_log: 'Document to log decisions in',
  channel_answers_title: 'Answer questions in a channel',
  channel_answers_description:
    'AI answers questions in a channel from your documents',
  channel_answers_action: 'Reply with AI',
  channel_answers_instructions:
    'Answer this question in its thread, from our documents, tasks and past messages, and link where the answer came from. If you cannot find it, say so and name who might know. Keep it short. Do not reply to messages that are not questions, or to a thread that already has an answer.',
  approvals_title: 'Collect what needs my approval',
  approvals_description: 'When I’m asked to approve something, make a task',
  approvals_action: 'Make a task with AI',
  approvals_instructions:
    'Make a task, assigned to me and not shared with my team, for this request: what needs deciding as its name, with who asked, a link to the message and its text. Never approve, reject or reply for me.',
  approvals_stepTitle: 'Make a task',
  approvals_stepSummary:
    'Asks AI whether a message that mentions you asks for an approval or a decision, and makes a private task that links to it.',
  approvals_stepSentence:
    'Make a task for each message that mentions me when {?asksApproval}.',
  approvals_knob_asksApproval: 'it asks me to approve or decide something',
  channel_digest_title: 'Channel digest',
  channel_digest_description: 'Weekdays at 5:30, what happened in my channels',
  channel_digest_action: 'Ask AI',
  channel_digest_instructions:
    'Sum up today’s messages in the channels I am in. Put first what is actionable for me, each with one line of context and a link to the thread. Then, by channel, the decisions made and questions still open. Leave out small talk and automated posts.',
  customer_followups_title: "Tell customers it's done",
  customer_followups_description:
    'When a task is done, draft a note to who asked',
  customer_followups_action: 'Draft with AI',
  customer_followups_instructions:
    'If this task came from, or links to, an email thread with someone outside my company, draft a reply on that thread telling them it is done, in my voice, with what changed in a sentence. Leave it as a draft; never send. Do nothing if there is no such thread.',
  questionnaire_title: 'Answer questionnaires',
  questionnaire_description:
    'Draft answers to a new questionnaire from your documents',
  questionnaire_action: 'Draft with AI',
  questionnaire_instructions:
    'Draft an answer to each question in this questionnaire from our documents and past questionnaires, and link the source of each answer. Mark every question you cannot answer from a source as needing a person; do not guess. Write the answers in a new document beside it and leave the original unchanged.',
  invoices_title: 'Task for invoices due soon',
  invoices_description: 'AI makes a task to pay each invoice due soon',
  invoices_action: 'Make a task with AI',
  invoices_instructions:
    'If this email is an invoice or a bill due within a week, make a High priority task to pay it, due a day before the bill is.',
  invoices_stepTitle: 'Task for invoices due soon',
  invoices_stepSummary:
    'Asks AI whether each new email is a bill due soon, and makes a task to pay it.',
  invoices_stepSentence:
    "When {?isInvoice} and it's due within {dueWithinDays} days, make a task to pay it with {priority} priority.",
  invoices_knob_isInvoice: "it's an invoice or bill to pay",
  invoices_knob_dueWithinDays: "Days until it's due",
  invoices_knob_priority: 'Task priority',
};
