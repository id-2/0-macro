import ts from 'typescript6';

/** Read documented requirements only. Runtime brokers enforce their own checks. */
export function hostData(indexSource: string, manifestSource: string) {
  const manifest = ts.createSourceFile(
    'packages/extension-sdk/src/generated/manifest.ts',
    manifestSource,
    ts.ScriptTarget.Latest,
    true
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

  const index = ts.createSourceFile(
    'packages/extension-sdk/src/index.ts',
    indexSource,
    ts.ScriptTarget.Latest,
    true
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
