import { OPEN } from './availability';
/**
 * Product introductions, based on the founder's README and product guides.
 * [[Macro Routines]] renders as that product's linked mention, and *asterisks*
 * italicize a word.
 */
export const productIntroductions: Partial<Record<string, readonly string[]>> =
  {
    Workspace: [
      'Most startups end up paying for Slack, Linear, Notion, HubSpot, Superhuman, and Calendly and still spend half their week copying links between them.',
      'We built Rox to replace those subscriptions with [[Rox Mail]], [[Rox Chat]], [[Rox Docs]], [[Rox Tasks]], [[Rox CRM]], and [[Rox Agents]] in one workspace so your software bill drops and your work actually stays connected.',
    ],
    'Company graph': [
      'A task almost never makes sense on its own because the real story is usually sitting in a customer email, a chat thread where someone debated the fix, or a spec doc.',
      'In Rox every @mention links both ways across [[Rox Mail]], [[Rox Chat]], [[Rox Docs]], and [[Rox Tasks]]. When you open a task you can jump right back to the email or pull request that started it without tracking anyone down for background.',
    ],
    'AI tagging': [
      'Most tools make you maintain separate folders and labels everywhere: Gmail labels in one tab, Linear labels in another, and Google Drive folders in a third. Nobody has time to keep them matching.',
      'Rox shares one set of tags across [[Rox Mail]], [[Rox Tasks]], [[Rox Docs]], and [[Rox Drive]]. Your [[Rox Agents]] and [[Rox Routines]] can tag incoming work by customer, topic, or urgency so one click pulls up everything related.',
    ],
    'Automatic permissions': [
      'You’ve probably run into this: you share a Google Doc link in Slack only to get a ping back saying “Hey, I can’t open it.” The problem is that permissions live outside your channels. What if permissions were granted the moment you shared something just like attaching a file to an email?',
      'Access in Rox follows [[Rox Chat]] membership. Share a doc, email, or task in a channel and everyone in it can open it. New teammates get the history on day one and people who leave lose access automatically.',
    ],
    'Workspace events': [
      'We want agents to be able to help when something happens at our company... but how do you know “when something happens”?',
      'If your company is spread across a bunch of software tools, there is no event system. Your agents have to constantly poll every business system to see what’s been updated and many tools don’t even expose MCPs for events!',
      'In Rox there are events for everything (customer email arriving in [[Rox Mail]], an @mention in [[Rox Chat]], or status changes in [[Rox Tasks]]) on one *unified* event bus so your agents only subscribe to one feed and [[Rox Routines]] can kick off when things happen.',
    ],
    'Unified search': [
      'You usually remember what a customer asked for rather than whether they said it in an email, a Slack thread, or on last Tuesday’s call.',
      'Rox indexes [[Rox Mail]], [[Rox Chat]], [[Rox Docs]], [[Rox Tasks]], [[Rox Drive]], and [[Rox Calls]] together in one search index. Both your team and [[Rox Agents]] search the same workspace and get linked sources back right away.',
    ],
    Email: [
      'There have been a million email clients that each did something well but none that had everything we wanted: superhuman speed, all our accounts in one inbox, auto-organization, and [[Rox Agents]] with frontier intelligence.',
      'Rox Mail does all of that. It makes email collaborative inside [[Rox Chat]], links threads straight to [[Rox Tasks]], and updates your [[Rox CRM]] automatically.',
    ],
    Tasks: [
      'Task trackers go stale fast when they live separately from [[Rox GitHub]] and your customer conversations because updating tickets by hand is too much friction.',
      'We designed [[Rox Tasks]] so you can create tasks right from [[Rox Chat]] or [[Rox Mail]] or let [[Rox Agents]] spin them up for you. Assign a task to a teammate or hand it to an agent to write the code or draft the deliverable.',
    ],
    Chat: [
      'Moving from Slack to a separate chatbot means re-explaining the whole thread and then pasting the answer back for everyone else. We built [[Rox Chat]] so your team and [[Rox Agents]] can work in the same conversation from the start.',
      'You can share threads from [[Rox Mail]], link [[Rox Docs]], and turn any message into [[Rox Tasks]] right inside a channel. Inline threads and Signal/Noise triage keep conversations readable so bringing agents into chat cuts down on noise instead of adding to it.',
    ],
    Docs: [
      'We really liked how Obsidian keeps everything in plain markdown that our agents can easily read and edit, and we liked how Notion handles @mentions and live team collaboration. We just didn’t want to pick one or get locked into a proprietary format and a single vendor’s AI.',
      '[[Rox Docs]] puts people and [[Rox Agents]] in the same live markdown editor and routes edits through a nearby server so typing together feels instant. You can @mention [[Rox Tasks]], [[Rox Mail]], and [[Rox Calls]] right in the page, keep writing offline, and export plain markdown whenever you want.',
    ],
    Calls: [
      `A lot of the important context in a company is spoken and until we have robots in the room with us it doesn't make it to our agents. Rox Calls fix this by injecting everything your team says into team-level memory. Your coding agents know about what was said at standup. Your marketing agents know about the idea kicked around on a call. All of this "just works" without sharing calls and worrying about permissions.`,
    ],
    CRM: [
      'The problem we had with standalone CRM was that the important conversations about a deal always happened outside it in Slack.',
      'We could open the record in HubSpot or Salesforce and still have to message the person working on it to find out what was actually going on.',
      'At first we blamed ourselves for not keeping everything updated. Then we realized the problem was the tool itself.',
      'Rox CRM connects customer records directly to [[Rox Mail]] and [[Rox Chat]]. It’s so easy to @mention a record that you actually will. Those conversations stay linked to the customer and [[Rox Agents]] keep the records up to date so you don’t have to.',
    ],
    Agents: [
      'It gets old re-explaining your company every time you open a new chat window and you don’t want to switch work tools every time a better model comes out.',
      `[[Rox Agents]] share one team memory built from your [[Rox Mail]], [[Rox Chat]], [[Rox Docs]], [[Rox Tasks]], and [[Rox Calls]]. You can switch models right inside Rox${OPEN.mcp ? ' or connect Claude Code, Codex, and Cursor over MCP' : ''} while keeping your memory portable in plain markdown.`,
    ],
    Calendar: [
      'Coordinating across work, personal, and teammate calendars on Google and Microsoft usually turns a simple meeting into five back-and-forth messages.',
      '[[Rox Calendar]] puts all your accounts into one fast view right beside [[Rox Chat]]. You can ask [[Rox Agents]] in a channel to find an open slot and send the invite while everyone still chooses what teammates can see.',
    ],
    Drive: [
      'Half the time the file you’re looking for is already somewhere in your company, you just can’t remember if it came in an email, a Slack upload, or a Google Drive folder.',
      '[[Rox Drive]] gathers attachments from [[Rox Mail]] and [[Rox Chat]] alongside your [[Rox Docs]] and [[Rox Spreadsheets]] in one searchable place. You can organize things into folders whenever you want without relying on manual filing to find anything later.',
    ],
    GitHub: [
      'A GitHub diff shows you *what* changed in the code, not *why* you made the change. That part usually lives in a customer email or a chat thread, and meanwhile the PR merged yesterday while the ticket still says “In progress.”',
      'Rox brings [[Rox GitHub]] pull requests right next to [[Rox Chat]], [[Rox Mail]], and [[Rox Tasks]]. You can read diffs in split screen, merge straight from the channel, and let PR updates move your task statuses automatically.',
    ],
    Spreadsheets: [
      'Getting help from AI on a spreadsheet usually means exporting a CSV, uploading it to a chat window, and copying cells back in by hand.',
      'With [[Rox Spreadsheets]] your team and [[Rox Agents]] edit the exact same sheet together. Pull live context from [[Rox Mail]], [[Rox Docs]], and [[Rox CRM]] alongside normal formulas, charts, and Excel or CSV imports.',
    ],
    Databases: [
      'We liked how easy Notion makes it to put information in a table. We also wanted the structure of a real database without building an internal app just to track applicants, vendors, or projects.',
      'Rox Databases are good when you want to track and sort things by their properties. Use typed fields, formulas, and related tables. Link each record straight to [[Rox Docs]], [[Rox Tasks]], and [[Rox Mail]].',
    ],
    Forms: [
      'Collecting answers with a form is easy enough. The annoying part is wiring up scripts to push responses into a tracker, check qualification rules, and send out a scheduling link afterward.',
      '[[Rox Forms]] sends every submission straight into [[Rox Databases]], filters leads with your rules, and hands qualified guests directly to [[Rox Booking Links]]. You can also ask [[Rox Agents]] to create and update the form for you.',
    ],
    Canvas: [
      'Whiteboards are great when you’re first sketching out a plan until the diagram goes stale a week later because nobody updates it alongside the real project.',
      '[[Rox Canvas]] lets you drop live @mentions of [[Rox Tasks]], [[Rox Docs]], [[Rox Mail]], and [[Rox Calls]] straight onto the board. Task cards keep showing their current status and open the real work in one click.',
    ],
    Snippets: [
      'We kept copying and pasting the same support replies, onboarding checklists, and agent prompts across the team and old versions kept floating around for months.',
      '[[Rox Snippets]] are shared markdown blocks stored in [[Rox Drive]]. Type ; inside [[Rox Docs]], [[Rox Chat]], [[Rox Tasks]], or an agent prompt to drop one in. Whenever you update the snippet once, everyone automatically gets the latest version.',
    ],
    'Booking links': [
      'Using a standalone scheduler like Calendly means another subscription to pay for and booking notes that sit disconnected from the rest of your customer history.',
      '[[Rox Booking Links]] lives right beside [[Rox Calendar]], [[Rox Mail]], and [[Rox CRM]]. You can book solo, collective, or round-robin meetings, put [[Rox Forms]] in front to qualify requests, and see every guest’s answers on their company record.',
    ],
    Routines: [
      'Hooking Zapier up across five different SaaS tools usually ends up as a pile of fragile automations, polling delays, and broken fields whenever something changes.',
      '[[Rox Routines]] runs [[Rox Agents]] directly on Rox’s event system. You can kick off work whenever [[Rox Mail]] arrives, [[Rox Tasks]] change status, or [[Rox Calls]] wrap up, or run any routine on a plain-English schedule.',
    ],
    Skills: [
      'Getting consistent results from an agent gets frustrating when everyone on the team is pasting their own slightly different prompt into every new chat.',
      '[[Rox Skills]] are reusable markdown guides stored right in [[Rox Drive]]. Write your code-review checklist or release-notes format once, refine it in one place, and either attach it with / or let [[Rox Agents]] pick it up on their own.',
    ],
  };
