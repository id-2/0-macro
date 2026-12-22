export default {
  title: 'Where to start',
  description: 'Pick an idea or write your own message.',
  loading: 'Loading ideas',
  showMore: 'Show more',
  showFewer: 'Show fewer',

  kind_request: 'Ready requests',
  kind_automation: 'Ready automations',
  kind_bot: 'Ready bots',
  hint_request: 'The text goes into the message field. You send it yourself.',
  hint_automation:
    'The bot gets a draft that stays off until you try it out and turn it on.',
  hint_bot: 'One more bot of your own, already set up for one job.',

  action_request: 'Insert',
  action_automation: 'Set up',
  action_bot: 'View',
  actionNamed: '{{action}}: {{title}}',
  connect: 'Connect',
  connectNamed: 'Connect {{service}} for “{{title}}”',
  service_mail: 'mail',
  service_calendar: 'calendar',
  needs: 'Connect {{service}} first',
  createFailed: "Couldn't create the automation. Try again.",
  connectFailed: "Couldn't connect {{service}}. Try again.",

  request_waiting_for_me: 'Who is waiting for my answer',
  request_waiting_for_me_text:
    'Look through my mail for the last seven days and find people who are still waiting for my answer. For each one, tell me what they asked and how long they have been waiting.',
  request_fit_today: 'Fit today into the hours I have',
  request_fit_today_text:
    'Help me plan the rest of today. Look at my tasks and meetings, ask me what cannot wait, and suggest a plan that really fits the time left.',
  request_missed_talk: 'What I missed in channels',
  request_missed_talk_text:
    'Tell me what was discussed in my channels since yesterday morning. Start with questions to me, then decisions. Skip small talk.',
  request_next_meeting: 'Get ready for my next meeting',
  request_next_meeting_text:
    'Find my next meeting with other people. Tell me who is coming, what we last talked about and which two questions are worth asking.',
  request_stuck_tasks: 'Tasks that have not moved',
  request_stuck_tasks_text:
    'Find my open tasks that nobody has touched for two weeks. For each one, suggest whether to do it, hand it over or close it.',
  request_notes_to_document: 'Turn rough notes into a document',
  request_notes_to_document_text:
    'I will send you rough notes in my next message. Turn them into a clear document with headings, and list separately what is missing or unclear.',
  request_month_invoices: 'Collect invoices for the month',
  request_month_invoices_text:
    'Find invoices and receipts in my mail for this month. Make a table: who sent it, the amount, the date and whether it is paid.',
  request_last_call: 'Recall what we agreed on a call',
  request_last_call_text:
    'Open my latest call and write down what was decided, who promised what and by when, and what was left open.',
  request_team_update: 'Write an update for the team',
  request_team_update_text:
    'Draft a short update for my team about what I finished this week and what comes next. Take the facts from my tasks and documents. Show me the text, but do not post it.',
  request_quiet_hours: 'Find two quiet hours',
  request_quiet_hours_text:
    'Look at my calendar for this week and find two hours in a row without meetings. Give me three options and wait for my choice before you add anything.',
  request_short_trip: 'Plan a short trip',
  request_short_trip_text:
    'Help me plan a trip for a few days. First ask me about dates, budget and company, then suggest two different plans and compare them.',
  request_drive_file: 'Find a file in Google Drive',
  request_drive_file_text:
    'Help me find a file in Google Drive. Ask me what I remember about it: the topic, who wrote it or when I saw it. Then show the closest matches.',

  automation_morning_mail: 'Mail worth opening first',
  automation_morning_mail_about:
    'On weekdays at 8:30, picks up to five new emails to start with.',
  automation_morning_mail_prompt:
    'Look at the mail that came since the last working morning. Pick at most five emails I should open first, and say in one line why each one matters. Do not answer, move or delete anything.',
  automation_day_tasks: 'Tasks for today',
  automation_day_tasks_about:
    'On weekdays at 9:00, reminds you what is due and what to begin with.',
  automation_day_tasks_prompt:
    'List my tasks that are due today or already late. Suggest which one to begin with and why. If there are none, say so in one sentence. Do not change the tasks.',
  automation_after_call: 'A follow-up after each call',
  automation_after_call_about:
    'When a call you joined ends, drafts a message to its participants.',
  automation_after_call_prompt:
    'The call that started this run is over. Write a short follow-up message to its participants: what we agreed, who does what and the next step. Leave it here as a draft for me and send nothing. If the call was not about work, skip it.',
  automation_open_mentions: 'Mentions without my answer',
  automation_open_mentions_about:
    'On weekdays at 16:00, shows where you were mentioned and stayed silent.',
  automation_open_mentions_prompt:
    'Find messages from the last working day where I was mentioned and have not answered. For each one, give the link, what is expected of me and a short suggested answer. Do not post anything.',
  automation_week_in_ten_lines: 'My week in ten lines',
  automation_week_in_ten_lines_about:
    'On Fridays at 16:30, sums up the week and what moves to the next one.',
  automation_week_in_ten_lines_prompt:
    'Sum up my working week in at most ten lines: what I finished, what moved forward, what got stuck and what to start with on Monday. Use only facts from my tasks, documents, calls and channels.',
  automation_tomorrow_start: 'How tomorrow begins',
  automation_tomorrow_start_about:
    'The evening before a working day at 19:00, shows the first meeting and tight spots.',
  automation_tomorrow_start_prompt:
    'Look at my calendar for tomorrow. Tell me when the first event starts, where meetings overlap or leave no break, and what I should prepare tonight. Do not change the calendar.',
  automation_new_documents: 'New documents of the week',
  automation_new_documents_about:
    'On Mondays at 10:00, tells what appeared in shared documents.',
  automation_new_documents_prompt:
    'Find documents shared with me that appeared in the last seven days. Give each one a line: what it is about, who wrote it and whether I need to read it. Put those that need my answer first.',
  automation_linear_week: 'Linear plan for the week',
  automation_linear_week_about:
    'On Mondays at 9:30, goes through your open Linear issues.',
  automation_linear_week_prompt:
    'Look at the Linear issues assigned to me. Show what is due this week, what blocks others and what has no estimate or date. Do not change the issues.',
};
