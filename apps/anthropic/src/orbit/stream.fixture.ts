// Loaded only by the subprocess test. Feed Anthropic's real SSE decoder a
// tool request followed by a visible answer, without opening a socket.
let requestCount = 0;
globalThis.fetch = Object.assign(
  async (_request: unknown, init?: RequestInit) => {
    const web = process.env.ORBIT_FIXTURE_WEB === "1";
    if (web && String(_request) === "https://api.firecrawl.dev/v2/search") {
      if (
        JSON.parse(String(init?.body)).query !== "agent benchmarks" ||
        new Headers(init?.headers).get("authorization") !==
          "Bearer fixture-search"
      )
        throw Error("Bad query or credential");
      return Response.json({
        success: true,
        data: {
          web: [{ title: "fixture evidence", url: "https://example.org/docs" }],
        },
      });
    }
    const budget = process.env.ORBIT_FIXTURE_BUDGET === "1";
    const cutoff = process.env.ORBIT_FIXTURE_CUTOFF === "1";
    const first = requestCount++ === 0;
    const body = JSON.parse(String(init?.body));
    const resume = process.env.ORBIT_FIXTURE_CONTINUE === "1";
    if (
      resume &&
      requestCount === 3 &&
      (body.tool_choice?.type !== "none" ||
        !JSON.stringify(body.messages).includes("input.txt:1 partial claim"))
    )
      throw Error("Missing continuation");
    if ((cutoff && requestCount === 3) || (budget && requestCount === 4)) {
      const history = JSON.stringify(body.messages);
      for (const marker of [
        "incomplete",
        budget ? "context_budget" : "max_tokens",
        "input.txt:1",
        "requiresFreshRead",
      ])
        if (!history.includes(marker)) throw Error("Missing partial history");
      if (
        history.includes("fixture value") ||
        history.includes("duplicateReads")
      )
        throw Error("Unexpected replay");
    }
    if (web) {
      const names = body.tools.map((t: any) => t.name);
      if (
        !names.includes("web_fetch") ||
        !names.includes("web_search") ||
        names.includes("read_file") ||
        JSON.stringify(body).includes("fixture-search") ||
        JSON.stringify(body).includes("Repository navigation") ||
        (first && body.tool_choice?.name !== "web_search")
      )
        throw Error("Unexpected model request");
    }
    if (
      !first &&
      requestCount === 2 &&
      !JSON.stringify(body.messages).includes(
        web ? "fixture evidence" : "fixture value",
      )
    )
      throw Error("Missing tool result");
    const events: { type: string; [key: string]: unknown }[] = [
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
          ? {
              type: "tool_use",
              id: "read",
              name: web ? "web_search" : "read_file",
              input: {},
            }
          : { type: "text", text: "" },
      },
      {
        type: "content_block_delta",
        index: 0,
        delta: first
          ? {
              type: "input_json_delta",
              partial_json: JSON.stringify(
                web ? { query: "agent benchmarks" } : { path: "input.txt" },
              ),
            }
          : {
              type: "text_delta",
              text:
                (budget || cutoff || resume) && requestCount === 2
                  ? "input.txt:1 partial claim"
                  : resume
                    ? " completed."
                    : "Visible answer",
            },
      },
      { type: "content_block_stop", index: 0 },
      {
        type: "message_delta",
        delta: {
          stop_reason: first
            ? "tool_use"
            : (budget || cutoff || resume) && requestCount === 2
              ? "max_tokens"
              : "end_turn",
          stop_sequence: null,
        },
        usage: { output_tokens: 5 },
      },
      { type: "message_stop" },
    ];
    if (budget && (requestCount === 2 || requestCount === 3)) {
      events.splice(
        4,
        1,
        {
          type: "content_block_start",
          index: 1,
          content_block: {
            type: "redacted_thinking",
            data: "private".repeat(12000),
          },
        },
        { type: "content_block_stop", index: 1 },
        {
          type: "content_block_start",
          index: 2,
          content_block: {
            type: "tool_use",
            id: "read" + requestCount,
            name: "read_file",
            input: {},
          },
        },
        {
          type: "content_block_delta",
          index: 2,
          delta: {
            type: "input_json_delta",
            partial_json: JSON.stringify({ path: "input.txt" }),
          },
        },
        { type: "content_block_stop", index: 2 },
        {
          type: "message_delta",
          delta: { stop_reason: "tool_use", stop_sequence: null },
          usage: { output_tokens: 5 },
        },
      );
    }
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
