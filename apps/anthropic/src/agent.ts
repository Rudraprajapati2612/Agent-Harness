
import Anthropic from "@anthropic-ai/sdk";
import { mkdir } from "node:fs/promises";
import { buildSystemPrompt, clip } from "./contex";
import { runTool, tools } from "./tools";

const [root, ...taskParts] = process.argv.slice(2);
const task = taskParts.join(" ");

if (!root || !task) {
  console.error("Give proper folder path and task");
  process.exit(1);
}

const client = new Anthropic({
  baseURL: "https://api.aicredits.in",
  authToken: process.env.AICREDITS_API_KEY
});

const model = "anthropic/claude-haiku-5-5";

const system = await buildSystemPrompt(root);

// Anthropic uses messages instead of Gemini history steps.
const messages: Anthropic.MessageParam[] = [
  {
    role: "user",
    content: task
  }
];

await mkdir("logs", { recursive: true });


let finished = false;

for (let turn = 1; turn <= 20 && !finished; turn++) {

  const req = {
    model,
    system,
    tools,
    messages,
    max_tokens: 4096
  };

  await Bun.write(
    `logs/turn-${turn}.json`,
    JSON.stringify(req, null, 2)
  );

  const res = await client.messages.create(req);

  // Save Claude's complete response in conversation history.
  messages.push({
    role: "assistant",
    content: res.content
  });

  // Find all requested tool calls.
  const calls = res.content.filter(
    (block) => block.type === "tool_use"
  );

  // No tool calls means Claude has finished its response.
  if (calls.length === 0) {
    const output = res.content
      .filter((block) => block.type === "text")
      .map((block) => block.text)
      .join("\n");

    console.log("\n========== CLAUDE RESPONSE ==========\n");
    console.log(output);
    console.log("\n=====================================\n");

    finished = true;
    continue;
  }

  // Execute requested tools.
  const results: Anthropic.ToolResultBlockParam[] = [];

  for (const call of calls) {

    console.log(
      `> ${call.name} ${JSON.stringify(call.input)}`
    );

    let text: string;
    let is_error = false;

    try {
      text = clip(
        await runTool(root, call.name, call.input)
      );
    } catch (e) {
      text = String(e);
      is_error = true;
    }

    results.push({
      type: "tool_result",
      tool_use_id: call.id,
      content: text,
      is_error
    });
  }

  // Send all tool results back in one user message.
  messages.push({
    role: "user",
    content: results
  });
}

if (!finished) {
  console.log("Stopped: reached 20 turns");
}
