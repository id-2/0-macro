/**
 * Which SDK methods spend the caller's AI allowance, worked out from what they
 * call, and the SDK's declarations without them. Code that type-checks against
 * those declarations spends nothing by itself.
 */

import { relative, sep } from 'node:path';
import ts from 'typescript6';

/** Operations that start AI work the caller pays for. */
export const PAID_OPERATIONS: ReadonlySet<string> = new Set([
  'agent-harness.classify',
  'agent-harness.controlAgentSession',
  'agent-harness.createAgentSession',
  // Puts the caller's words in a turn that is waiting to run.
  'agent-harness.editQueuedAction',
  'agent-harness.extract',
  // Synthesizes the sample unless one is cached.
  'agent-harness.getAgentVoiceSample',
  'cognition.decisions',
  'cognition.decisionsBatch',
  'cognition.fetchWebPage',
  'cognition.generateDatabaseQuery',
  'cognition.generateImage',
  // Reads the page through a model when Notion can't be read directly.
  'cognition.importNotionPage',
  'cognition.searchWeb',
  // Reads pages through a model when the source can't be read directly.
  'cognition.runImportHandler',
  'cognition.sendChatMessage',
  'cognition.structuredCompletion',
  'email.draftReply',
  'scheduled-action.draftRoutine',
  'scheduled-action.startRoutineDraftJob',
  'storage.editCanvasWithAi',
  'storage.editDocumentWithAi',
  'storage.editSpreadsheetWithAi',
]);

/**
 * Operations that can answer 402 yet start no AI work for the caller's
 * allowance: plan and seat limits, billing itself, and routines, whose runs
 * need a consent of their own. Choosing a mode is free to the caller.
 */
export const OTHER_PAYMENT_OPERATIONS: ReadonlySet<string> = new Set([
  'agent-harness.chooseAgentMode',
  'auth.changePlan',
  'auth.createAiCreditCheckout',
  'auth.initGmailLink',
  'auth.initOutlookLink',
  'auth.patchTeamMemberPlan',
  'auth.purchaseAiCredits',
  'auth.updateAiBillingAutoReload',
  'auth.updateAiBillingOverage',
  'email.imapConnect',
  'email.initUser',
  'scheduled-action.activateScheduledActionTemplate',
  'scheduled-action.createScheduledAction',
  'scheduled-action.executeScheduledActionNow',
  'scheduled-action.setScheduledActionEnabled',
  'scheduled-action.spawnSubRoutine',
  'scheduled-action.updateScheduledAction',
]);

type Body = ts.FunctionLikeDeclaration;

const GENERATED = /^generated\/([^/]+)\/sdk\.gen\.ts$/;

/** `path#Class.member` for a class member of the SDK, `static` ones apart. */
function memberKey(path: string, node: ts.ClassElement): string | undefined {
  const owner = node.parent;
  if (!ts.isClassDeclaration(owner) || !owner.name || !node.name) return;
  const kind = ts.getCombinedModifierFlags(node) & ts.ModifierFlags.Static;
  return `${path}#${owner.name.text}${kind ? '::' : '.'}${node.name.getText()}`;
}

/** The functions an identifier can run: itself, or a property's accessors. */
function bodies(checker: ts.TypeChecker, node: ts.Identifier): Body[] {
  let symbol = checker.getSymbolAtLocation(node);
  if (symbol && symbol.flags & ts.SymbolFlags.Alias)
    symbol = checker.getAliasedSymbol(symbol);
  return (symbol?.declarations ?? []).flatMap((declaration) => {
    // A function kept in a constant or a property is run through its name.
    const value =
      (ts.isVariableDeclaration(declaration) ||
        ts.isPropertyDeclaration(declaration)) &&
      declaration.initializer
        ? declaration.initializer
        : declaration;
    return ts.isFunctionLike(value) && (value as Body).body
      ? [value as Body]
      : [];
  });
}

/**
 * The class members of the SDK that reach a paid operation, and the generated
 * operations themselves, by `path#Class.member`. A reference counts as a call, so a method handed on as
 * a callback is followed too.
 */
export function paidMembers(program: ts.Program, sdkRoot: string): Set<string> {
  const checker = program.getTypeChecker();
  const pathOf = (node: ts.Node) =>
    relative(sdkRoot, node.getSourceFile().fileName).split(sep).join('/');
  const callers = new Map<Body, Set<Body>>();
  const paid = new Set<Body>();
  const seen = new Set<string>();

  function visit(node: Body) {
    const service = GENERATED.exec(pathOf(node))?.[1];
    if (service) {
      const operation = `${service}.${node.name?.getText()}`;
      if (PAID_OPERATIONS.has(operation)) {
        paid.add(node);
        seen.add(operation);
      }
      return;
    }
    const walk = (child: ts.Node) => {
      if (ts.isIdentifier(child))
        for (const target of bodies(checker, child))
          if (target !== node) {
            const known = callers.get(target) ?? new Set();
            callers.set(target, known.add(node));
          }
      ts.forEachChild(child, walk);
    };
    if (node.body) walk(node.body);
  }

  const collect = (node: ts.Node) => {
    if (ts.isFunctionLike(node) && (node as Body).body) visit(node as Body);
    ts.forEachChild(node, collect);
  };
  for (const file of program.getSourceFiles()) {
    const path = pathOf(file);
    if (path.startsWith('src/') || GENERATED.test(path)) collect(file);
  }
  for (const operation of PAID_OPERATIONS)
    if (!seen.has(operation)) throw new Error(`unknown paid ${operation}`);

  // Everything that calls a paid function is paid.
  for (const node of paid)
    for (const caller of callers.get(node) ?? []) paid.add(caller);

  const members = new Set<string>();
  for (const node of paid) {
    // An arrow in a property or a nested function belongs to its member.
    let member: ts.Node | undefined = node;
    while (member && !ts.isClassElement(member)) member = member.parent;
    const path = pathOf(node);
    const key = member && memberKey(path, member);
    if (key) members.add(key);
  }
  return members;
}

/**
 * The declaration files that declare a paid member, without it, by the path
 * they are emitted to.
 */
export function withoutPaid(
  files: Record<string, string>,
  members: ReadonlySet<string>
): Record<string, string> {
  const left = new Set(members);
  const changed: Record<string, string> = {};
  for (const [path, text] of Object.entries(files)) {
    const source = path.replace(/\.d\.ts$/, '.ts');
    const file = ts.createSourceFile(path, text, ts.ScriptTarget.Latest, true);
    const cuts: [number, number][] = [];
    const visit = (node: ts.Node) => {
      const key = ts.isClassElement(node) && memberKey(source, node);
      if (key && members.has(key)) {
        cuts.push([node.getFullStart(), node.end]);
        left.delete(key);
      }
      ts.forEachChild(node, visit);
    };
    visit(file);
    if (cuts.length)
      changed[path] = cuts.reduceRight(
        (rest, [start, end]) => rest.slice(0, start) + rest.slice(end),
        text
      );
  }
  if (left.size)
    throw new Error(
      `paid members with no declaration: ${[...left].join(', ')}`
    );
  return changed;
}
