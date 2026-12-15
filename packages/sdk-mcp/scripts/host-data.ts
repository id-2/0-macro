import ts from 'typescript6';

// The parser recovers partial objects from invalid code. Check syntax before
// trusting the extracted entries, even when an object looks complete.
function parseHostSource(fileName: string, source: string) {
  const { diagnostics } = ts.transpileModule(source, {
    fileName,
    compilerOptions: {
      target: ts.ScriptTarget.Latest,
      module: ts.ModuleKind.ESNext,
    },
    reportDiagnostics: true,
  });
  if (diagnostics?.length) throw new Error(`Invalid TypeScript in ${fileName}`);
  return ts.createSourceFile(fileName, source, ts.ScriptTarget.Latest, true);
}

/** Read documented requirements only. Runtime brokers enforce their own checks. */
export function hostData(indexSource: string, manifestSource: string) {
  const manifest = parseHostSource(
    'packages/extension-sdk/src/generated/manifest.ts',
    manifestSource
  );
  const [alias, ...otherAliases] = manifest.statements
    .filter(ts.isTypeAliasDeclaration)
    .filter((node) => node.name.text === 'Capability');
  if (!alias || otherAliases.length)
    throw new Error('Expected one Capability declaration');

  const literals = ts.isUnionTypeNode(alias.type)
    ? alias.type.types
    : [alias.type];
  const capabilities = literals.map((node) => {
    if (!ts.isLiteralTypeNode(node) || !ts.isStringLiteral(node.literal))
      throw new Error('Capability must contain only string literals');
    return node.literal.text;
  });

  const index = parseHostSource(
    'packages/extension-sdk/src/index.ts',
    indexSource
  );
  const [host, ...otherHosts] = index.statements
    .filter(ts.isInterfaceDeclaration)
    .filter((node) => node.name.text === 'HostData');
  if (!host?.members.length || otherHosts.length || host.heritageClauses)
    throw new Error('Expected one self-contained HostData interface');

  const names = new Set<string>();
  const calls = host.members.flatMap((group) => {
    if (
      !ts.isPropertySignature(group) ||
      !ts.isIdentifier(group.name) ||
      !group.type ||
      !ts.isTypeLiteralNode(group.type) ||
      !group.type.members.length
    )
      throw new Error('Expected an inline HostData group');

    const prefix = group.name.text;
    return group.type.members.map((method) => {
      if (!ts.isMethodSignature(method) || !ts.isIdentifier(method.name))
        throw new Error(`Expected a method in HostData.${prefix}`);
      const name = `${prefix}.${method.name.text}`;
      if (names.has(name)) throw new Error(`Duplicate HostData call ${name}`);
      names.add(name);

      // Only the prefix before the colon lists required capabilities. Prose
      // after it can contain other identifiers in backticks.
      const docs = ts.getJSDocCommentsAndTags(method).filter(ts.isJSDoc);
      const comment = ts.getTextOfJSDocComment(docs[0]?.comment);
      const [header] = comment?.split(':', 1) ?? [];
      if (!header || docs.length !== 1)
        throw new Error(`Missing or ambiguous capability for ${name}`);
      const required = header.split('+').map((part) => {
        const capability = /^`([^`]+)`$/.exec(part.trim())?.[1];
        if (!capability || !capabilities.includes(capability))
          throw new Error(`Invalid capability for ${name}: ${part}`);
        return capability;
      });
      const { line } = index.getLineAndCharacterOfPosition(method.getStart());
      return { name, capabilities: required, line: line + 1 };
    });
  });

  return { capabilities, calls };
}

function capabilityTable(file: string, source: string, capabilities: string[]) {
  const tree = parseHostSource(file, source);
  const [table, ...others] = tree.statements
    .filter(ts.isVariableStatement)
    .flatMap((statement) => [...statement.declarationList.declarations])
    .filter(
      (node) =>
        ts.isIdentifier(node.name) && node.name.text === 'DATA_CAPABILITIES'
    );
  if (
    !table?.initializer ||
    others.length ||
    !(table.parent.flags & ts.NodeFlags.Const)
  )
    throw new Error(`Expected one const DATA_CAPABILITIES in ${file}`);

  let value = table.initializer;
  while (
    ts.isAsExpression(value) ||
    ts.isSatisfiesExpression(value) ||
    ts.isParenthesizedExpression(value)
  )
    value = value.expression;
  if (!ts.isObjectLiteralExpression(value))
    throw new Error(`Expected a literal DATA_CAPABILITIES in ${file}`);

  const entries = new Map<string, string>();
  for (const property of value.properties) {
    if (
      !ts.isPropertyAssignment(property) ||
      !ts.isStringLiteral(property.name) ||
      !ts.isStringLiteral(property.initializer)
    )
      throw new Error(`Expected literal method and capability in ${file}`);
    const name = property.name.text;
    const capability = property.initializer.text;
    if (entries.has(name))
      throw new Error(`Duplicate method ${name} in ${file}`);
    if (!capabilities.includes(capability))
      throw new Error(`Invalid capability for ${name} in ${file}`);
    entries.set(name, capability);
  }
  return entries;
}

/** Compare declarations only. Runtime guards can impose additional checks or exceptions. */
export function hostRequirements(
  documented: ReturnType<typeof hostData>,
  brokerSource: string,
  testingSource: string
) {
  const docs = new Map(
    documented.calls.map((call) => [call.name, call.capabilities])
  );
  const web = capabilityTable(
    'broker.ts',
    brokerSource,
    documented.capabilities
  );
  const tests = capabilityTable(
    'testing.ts',
    testingSource,
    documented.capabilities
  );
  const names = new Set([...docs.keys(), ...web.keys(), ...tests.keys()]);
  return [...names].sort().map((name) => {
    const required = [...(docs.get(name) ?? [])].sort();
    const broker = web.get(name) ?? null;
    const testing = tests.get(name) ?? null;
    return {
      name,
      documented: required,
      broker,
      testing,
      differs:
        required.length !== 1 || required[0] !== broker || broker !== testing,
    };
  });
}
