// Loaded only by the subprocess test. Feed Anthropic's real SSE decoder a
// tool request followed by a visible answer, without opening a socket.
let requestCount = 0;
globalThis.fetch = Object.assign(
  async (_request: unknown, init?: RequestInit) => {
    const first = requestCount++ === 0;
    const body = JSON.parse(String(init?.body));
    if (!first && !JSON.stringify(body.messages).includes("fixture value"))
      throw Error("Missing tool result");
    const events = [
      {
        type: "message_start",
        message: {
          id: "msg_" + requestCount,
          type: "message",
          role: "assistant",
          model: body.model,
          content: [],
          usage: {
            input_tokens: 20,
            output_tokens: 0,
            cache_read_input_tokens: 4,
            cache_creation_input_tokens: 2,
          },
        },
      },
      {
        type: "content_block_start",
        index: 0,
        content_block: first
          ? { type: "tool_use", id: "read", name: "read_file", input: {} }
          : { type: "text", text: "" },
      },
      {
        type: "content_block_delta",
        index: 0,
        delta: first
          ? {
              type: "input_json_delta",
              partial_json: JSON.stringify({ path: "input.txt" }),
            }
          : { type: "text_delta", text: "Visible answer" },
      },
      { type: "content_block_stop", index: 0 },
      {
        type: "message_delta",
        delta: {
          stop_reason: first ? "tool_use" : "end_turn",
          stop_sequence: null,
        },
        usage: { output_tokens: 5 },
      },
      { type: "message_stop" },
    ];
    return new Response(
      events
        .map(
          (e) => "event: " + e.type + "\ndata: " + JSON.stringify(e) + "\n\n",
        )
        .join(""),
      { headers: { "content-type": "text/event-stream" } },
    );
  },
  { preconnect: fetch.preconnect },
) as typeof fetch;
