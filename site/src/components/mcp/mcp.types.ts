export interface ToolCall {
  tool: string;
  args: string;
}

export interface SetupStep {
  title: string;
  name: string;
  command: string;
}
