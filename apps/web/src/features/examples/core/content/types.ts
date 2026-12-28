export type ExampleTaskStatus = 'done' | 'inProgress' | 'notStarted';

export type ExampleTask = {
  title: string;
  status: ExampleTaskStatus;
  /** A role, never a person's name. */
  owner: string;
  due: string;
};

/** One thing an example is made of, shown read-only on its page. */
export type ExampleMaterial =
  | { kind: 'document'; id: string; title: string; markdown: string }
  | { kind: 'tasks'; id: string; title: string; tasks: readonly ExampleTask[] };

/** An example in one language. Every company, number, and date is made up. */
export type ExampleContent = {
  title: string;
  /** What the card says, in one or two sentences. */
  summary: string;
  materials: readonly ExampleMaterial[];
};
