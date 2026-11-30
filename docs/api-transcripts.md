# API transcripts: OpenAI Responses API on Azure

Real requests and responses recorded on 2026-11-07 against our Azure OpenAI deployment (`gpt-5-mini`), while designing the provider (spec: issue #3). Use them as the source for test fixtures. They also record what we verified about the API.

## Anonymization

The recordings are anonymized before going into the repo:

- **Server-issued ids** (`resp_…`, `rs_…`, `msg_…`, `fc_…`, `call_…`) are replaced with stable synthetic ids that keep their prefix. Example: `rs_a01`. Within one transcript, the same original id always maps to the same synthetic id, so the links between events (e.g. `item_id` in a delta → `id` of the item) still hold.
- **`encrypted_content`** (encrypted reasoning) is replaced with `ENCRYPTED_REASONING_PLACEHOLDER_<n>`. The real blobs are tied to our Azure resource and are meaningless to anyone else. To the provider they are opaque strings, so a placeholder tests the same thing.
- **`obfuscation`** (random padding the API adds to deltas) is replaced with `x` characters of the same length.
- The **Azure endpoint** (resource name) and the **API key** never appear. Requests below use `$AZURE_OPENAI_ENDPOINT` and `$AZURE_OPENAI_KEY`.

Everything else is unchanged: event order, field order, the server's compact JSON style, the text (including non-ASCII such as `×`), token counts and line endings. The SSE stream was checked so that re-serializing the original JSON gives the original bytes, which means only the replaced values differ.

All requests: `POST $AZURE_OPENAI_ENDPOINT/openai/v1/responses`, header `api-key: $AZURE_OPENAI_KEY`, `Content-Type: application/json`, no `api-version` parameter.

## Transcript 1: streamed answer with reasoning (SSE)

Request:

```json
{"model":"gpt-5-mini","input":"Ile to 17*23?","stream":true,"store":false,"reasoning":{"effort":"low","summary":"auto"},"include":["reasoning.encrypted_content"]}
```

Notes:
- It was recorded **with** `summary: "auto"`, so it contains `reasoning_summary_*` events and a non-empty `summary` in the reasoning item.
- 121 events, each `event:` + `data:` + a blank line. LF (`\n`) line endings only, no `[DONE]` sentinel. The stream ends after `response.completed`. As a fixture file, the bytes are exactly the content of the block below, ending with `\n\n` after the last `data:` line.
- The response has two output items: `rs_a01` (reasoning) and `msg_a01` (assistant message). The 27 `response.output_text.delta` deltas concatenate to exactly the `text` of `msg_a01` in `response.output_item.done`: `17 × 23 = 391.\n\n(17×20 = 340; 17×3 = 51; 340 + 51 = 391)`.
- `encrypted_content` differs between `output_item.added`, `output_item.done` and `response.completed` (placeholders `_a01`, `_a02`, `_a03`). The one to keep is the one in `output_item.done`.
- Usage in `response.completed`: `input_tokens` 14, `output_tokens` 108, `output_tokens_details.reasoning_tokens` 64.
- `response.created` echoes defaults worth knowing: `"store":true` is the server default (so we must send `false`), and `"reasoning":{"context":"current_turn",…}`.

```text
event: response.created
data: {"type":"response.created","response":{"id":"resp_a01","object":"response","created_at":1794069674,"status":"in_progress","access_programs":null,"background":false,"completed_at":null,"content_filters":null,"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":null,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"low","mode":"standard","summary":"detailed"},"safety_identifier":null,"service_tier":"auto","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":null,"user":null,"metadata":{}},"sequence_number":0}

event: response.in_progress
data: {"type":"response.in_progress","response":{"id":"resp_a01","object":"response","created_at":1794069674,"status":"in_progress","access_programs":null,"background":false,"completed_at":null,"content_filters":null,"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":null,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"low","mode":"standard","summary":"detailed"},"safety_identifier":null,"service_tier":"auto","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":null,"user":null,"metadata":{}},"sequence_number":1}

event: response.output_item.added
data: {"type":"response.output_item.added","item":{"id":"rs_a01","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_a01","summary":[]},"output_index":0,"sequence_number":2}

event: response.reasoning_summary_part.added
data: {"type":"response.reasoning_summary_part.added","item_id":"rs_a01","output_index":0,"part":{"type":"summary_text","text":""},"sequence_number":3,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"**Calculating multiplication in Polish**\n\nThe","item_id":"rs_a01","obfuscation":"xxx","output_index":0,"sequence_number":4,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" user","item_id":"rs_a01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":5,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" asked","item_id":"rs_a01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":6,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":",","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":7,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" \"","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":8,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"I","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":9,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"le","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":10,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" to","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":11,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" 17","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":12,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"*","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":13,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"23","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":14,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"?\"","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":15,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" which","item_id":"rs_a01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":16,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" means","item_id":"rs_a01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":17,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" \"","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":18,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"How","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":19,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" much","item_id":"rs_a01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":20,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" is","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":21,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" 17","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":22,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"*","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":23,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"23","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":24,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"?\"","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":25,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" This","item_id":"rs_a01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":26,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" is","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":27,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" a","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":28,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" straightforward","item_id":"rs_a01","obfuscation":"","output_index":0,"sequence_number":29,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" multiplication","item_id":"rs_a01","obfuscation":"x","output_index":0,"sequence_number":30,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" problem","item_id":"rs_a01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":31,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":".","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":32,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" The","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":33,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" answer","item_id":"rs_a01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":34,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" is","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":35,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" 391","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":36,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":",","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":37,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" and","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":38,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" I","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":39,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" could","item_id":"rs_a01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":40,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" break","item_id":"rs_a01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":41,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" it","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":42,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" down","item_id":"rs_a01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":43,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" briefly","item_id":"rs_a01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":44,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":":","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":45,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" calculating","item_id":"rs_a01","obfuscation":"xxxx","output_index":0,"sequence_number":46,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" 17","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":47,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" *","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":48,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" 20","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":49,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" gives","item_id":"rs_a01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":50,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" 340","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":51,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":",","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":52,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" and","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":53,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" then","item_id":"rs_a01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":54,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" 17","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":55,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" *","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":56,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" 3","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":57,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" equals","item_id":"rs_a01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":58,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" 51","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":59,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":".","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":60,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" Adding","item_id":"rs_a01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":61,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" these","item_id":"rs_a01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":62,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" two","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":63,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" together","item_id":"rs_a01","obfuscation":"xxxxxxx","output_index":0,"sequence_number":64,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" results","item_id":"rs_a01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":65,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" in","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":66,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" 391","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":67,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":".","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":68,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" I","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":69,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"’ll","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":70,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" ensure","item_id":"rs_a01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":71,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" to","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":72,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" keep","item_id":"rs_a01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":73,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" the","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":74,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" answer","item_id":"rs_a01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":75,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" concise","item_id":"rs_a01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":76,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" and","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":77,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" provide","item_id":"rs_a01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":78,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" it","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":79,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" in","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":80,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" Polish","item_id":"rs_a01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":81,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":".","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":82,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" Let","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":83,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"’s","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":84,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" finalize","item_id":"rs_a01","obfuscation":"xxxxxxx","output_index":0,"sequence_number":85,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" this","item_id":"rs_a01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":86,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"!","item_id":"rs_a01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":87,"summary_index":0}

event: response.reasoning_summary_text.done
data: {"type":"response.reasoning_summary_text.done","item_id":"rs_a01","output_index":0,"sequence_number":88,"summary_index":0,"text":"**Calculating multiplication in Polish**\n\nThe user asked, \"Ile to 17*23?\" which means \"How much is 17*23?\" This is a straightforward multiplication problem. The answer is 391, and I could break it down briefly: calculating 17 * 20 gives 340, and then 17 * 3 equals 51. Adding these two together results in 391. I’ll ensure to keep the answer concise and provide it in Polish. Let’s finalize this!"}

event: response.reasoning_summary_part.done
data: {"type":"response.reasoning_summary_part.done","item_id":"rs_a01","output_index":0,"part":{"type":"summary_text","text":"**Calculating multiplication in Polish**\n\nThe user asked, \"Ile to 17*23?\" which means \"How much is 17*23?\" This is a straightforward multiplication problem. The answer is 391, and I could break it down briefly: calculating 17 * 20 gives 340, and then 17 * 3 equals 51. Adding these two together results in 391. I’ll ensure to keep the answer concise and provide it in Polish. Let’s finalize this!"},"sequence_number":89,"summary_index":0}

event: response.output_item.done
data: {"type":"response.output_item.done","item":{"id":"rs_a01","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_a02","summary":[{"type":"summary_text","text":"**Calculating multiplication in Polish**\n\nThe user asked, \"Ile to 17*23?\" which means \"How much is 17*23?\" This is a straightforward multiplication problem. The answer is 391, and I could break it down briefly: calculating 17 * 20 gives 340, and then 17 * 3 equals 51. Adding these two together results in 391. I’ll ensure to keep the answer concise and provide it in Polish. Let’s finalize this!"}]},"output_index":0,"sequence_number":90}

event: response.output_item.added
data: {"type":"response.output_item.added","item":{"id":"msg_a01","type":"message","status":"in_progress","content":[],"role":"assistant"},"output_index":1,"sequence_number":91}

event: response.content_part.added
data: {"type":"response.content_part.added","content_index":0,"item_id":"msg_a01","output_index":1,"part":{"type":"output_text","annotations":[],"logprobs":[],"text":""},"sequence_number":92}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"17","item_id":"msg_a01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":93}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" ×","item_id":"msg_a01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":94}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" ","item_id":"msg_a01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":95}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"23","item_id":"msg_a01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":96}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" =","item_id":"msg_a01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":97}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" ","item_id":"msg_a01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":98}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"391","item_id":"msg_a01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":99}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":".\n\n","item_id":"msg_a01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":100}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"(","item_id":"msg_a01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":101}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"17","item_id":"msg_a01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":102}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"×","item_id":"msg_a01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":103}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"20","item_id":"msg_a01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":104}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" =","item_id":"msg_a01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":105}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" ","item_id":"msg_a01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":106}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"340","item_id":"msg_a01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":107}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":";","item_id":"msg_a01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":108}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" 17","item_id":"msg_a01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":109}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"×3","item_id":"msg_a01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":110}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" = ","item_id":"msg_a01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":111}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"51;","item_id":"msg_a01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":112}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" 340","item_id":"msg_a01","logprobs":[],"obfuscation":"xxxxxxxxxxxx","output_index":1,"sequence_number":113}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" + ","item_id":"msg_a01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":114}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"51 =","item_id":"msg_a01","logprobs":[],"obfuscation":"xxxxxxxxxxxx","output_index":1,"sequence_number":115}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" 391)","item_id":"msg_a01","logprobs":[],"obfuscation":"xxxxxxxxxxx","output_index":1,"sequence_number":116}

event: response.output_text.done
data: {"type":"response.output_text.done","content_index":0,"item_id":"msg_a01","logprobs":[],"output_index":1,"sequence_number":117,"text":"17 × 23 = 391.\n\n(17×20 = 340; 17×3 = 51; 340 + 51 = 391)"}

event: response.content_part.done
data: {"type":"response.content_part.done","content_index":0,"item_id":"msg_a01","output_index":1,"part":{"type":"output_text","annotations":[],"logprobs":[],"text":"17 × 23 = 391.\n\n(17×20 = 340; 17×3 = 51; 340 + 51 = 391)"},"sequence_number":118}

event: response.output_item.done
data: {"type":"response.output_item.done","item":{"id":"msg_a01","type":"message","status":"completed","content":[{"type":"output_text","annotations":[],"logprobs":[],"text":"17 × 23 = 391.\n\n(17×20 = 340; 17×3 = 51; 340 + 51 = 391)"}],"role":"assistant"},"output_index":1,"sequence_number":119}

event: response.completed
data: {"type":"response.completed","response":{"id":"resp_a01","object":"response","created_at":1794069674,"status":"completed","access_programs":null,"background":false,"completed_at":1794069676,"content_filters":[{"blocked":false,"source_type":"prompt","content_filter_raw":[],"content_filter_results":{"hate":{"filtered":false,"severity":"safe"},"sexual":{"filtered":false,"severity":"safe"},"violence":{"filtered":false,"severity":"safe"},"self_harm":{"filtered":false,"severity":"safe"},"jailbreak":{"detected":false,"filtered":false}},"content_filter_offsets":{"start_offset":0,"end_offset":1145,"check_offset":0}},{"blocked":false,"source_type":"completion","content_filter_raw":[],"content_filter_results":{"protected_material_code":{"detected":false,"filtered":false},"protected_material_text":{"detected":false,"filtered":false},"hate":{"filtered":false,"severity":"safe"},"sexual":{"filtered":false,"severity":"safe"},"violence":{"filtered":false,"severity":"safe"},"self_harm":{"filtered":false,"severity":"safe"}},"content_filter_offsets":{"start_offset":0,"end_offset":249,"check_offset":0}}],"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":null,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[{"id":"rs_a01","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_a03","summary":[{"type":"summary_text","text":"**Calculating multiplication in Polish**\n\nThe user asked, \"Ile to 17*23?\" which means \"How much is 17*23?\" This is a straightforward multiplication problem. The answer is 391, and I could break it down briefly: calculating 17 * 20 gives 340, and then 17 * 3 equals 51. Adding these two together results in 391. I’ll ensure to keep the answer concise and provide it in Polish. Let’s finalize this!"}]},{"id":"msg_a01","type":"message","status":"completed","content":[{"type":"output_text","annotations":[],"logprobs":[],"text":"17 × 23 = 391.\n\n(17×20 = 340; 17×3 = 51; 340 + 51 = 391)"}],"role":"assistant"}],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"low","mode":"standard","summary":"detailed"},"safety_identifier":null,"service_tier":"default","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":{"input_tokens":14,"input_tokens_details":{"cache_write_tokens":0,"cached_tokens":0},"output_tokens":108,"output_tokens_details":{"reasoning_tokens":64},"total_tokens":122},"user":null,"metadata":{}},"sequence_number":120}

```

## Transcript 2: non-streamed answer with reasoning (JSON)

Request (the first turn of the history round-trip experiment):

```json
{"model":"gpt-5-mini","store":false,"reasoning":{"effort":"low","summary":"auto"},"include":["reasoning.encrypted_content"],"input":[{"role":"user","content":"Pick a random 3-digit number and remember it. Reply only with OK."}]}
```

Response (pretty-printed by us; `summary` is empty here, as the reasoning was too short):

```json
{
  "id": "resp_b01",
  "object": "response",
  "created_at": 1794074926,
  "status": "completed",
  "access_programs": null,
  "background": false,
  "completed_at": 1794074928,
  "content_filters": [
    {
      "blocked": false,
      "source_type": "prompt",
      "content_filter_raw": [],
      "content_filter_results": {
        "hate": {
          "filtered": false,
          "severity": "safe"
        },
        "sexual": {
          "filtered": false,
          "severity": "safe"
        },
        "violence": {
          "filtered": false,
          "severity": "safe"
        },
        "self_harm": {
          "filtered": false,
          "severity": "safe"
        },
        "jailbreak": {
          "detected": false,
          "filtered": false
        }
      },
      "content_filter_offsets": {
        "start_offset": 0,
        "end_offset": 1197,
        "check_offset": 0
      }
    },
    {
      "blocked": false,
      "source_type": "completion",
      "content_filter_raw": [],
      "content_filter_results": {
        "protected_material_code": {
          "detected": false,
          "filtered": false
        },
        "protected_material_text": {
          "detected": false,
          "filtered": false
        },
        "hate": {
          "filtered": false,
          "severity": "safe"
        },
        "sexual": {
          "filtered": false,
          "severity": "safe"
        },
        "violence": {
          "filtered": false,
          "severity": "safe"
        },
        "self_harm": {
          "filtered": false,
          "severity": "safe"
        }
      },
      "content_filter_offsets": {
        "start_offset": 0,
        "end_offset": 363,
        "check_offset": 0
      }
    }
  ],
  "error": null,
  "frequency_penalty": 0.0,
  "incomplete_details": null,
  "instructions": null,
  "max_output_tokens": null,
  "max_tool_calls": null,
  "model": "gpt-5-mini",
  "moderation": null,
  "output": [
    {
      "id": "rs_b01",
      "type": "reasoning",
      "content": [],
      "encrypted_content": "ENCRYPTED_REASONING_PLACEHOLDER_b01",
      "summary": []
    },
    {
      "id": "msg_b01",
      "type": "message",
      "status": "completed",
      "content": [
        {
          "type": "output_text",
          "annotations": [],
          "logprobs": [],
          "text": "OK"
        }
      ],
      "role": "assistant"
    }
  ],
  "parallel_tool_calls": true,
  "presence_penalty": 0.0,
  "previous_response_id": null,
  "prompt_cache_key": null,
  "prompt_cache_retention": "in_memory",
  "reasoning": {
    "context": "current_turn",
    "effort": "low",
    "mode": "standard",
    "summary": "detailed"
  },
  "safety_identifier": null,
  "service_tier": "default",
  "store": false,
  "temperature": 1.0,
  "text": {
    "format": {
      "type": "text"
    },
    "verbosity": "medium"
  },
  "tool_choice": "auto",
  "tool_usage": {
    "image_gen": {
      "input_tokens": 0,
      "input_tokens_details": {
        "image_tokens": 0,
        "text_tokens": 0
      },
      "output_tokens": 0,
      "output_tokens_details": {
        "image_tokens": 0,
        "text_tokens": 0
      },
      "total_tokens": 0
    },
    "web_search": {
      "num_requests": 0
    }
  },
  "tools": [],
  "top_logprobs": 0,
  "top_p": 1.0,
  "truncation": "disabled",
  "usage": {
    "input_tokens": 22,
    "input_tokens_details": {
      "cache_write_tokens": 0,
      "cached_tokens": 0
    },
    "output_tokens": 94,
    "output_tokens_details": {
      "reasoning_tokens": 64
    },
    "total_tokens": 116
  },
  "user": null,
  "metadata": {}
}
```

## Transcript 3: function call (JSON)

Request:

```json
{"model":"gpt-5-mini","store":false,"tools":[{"type":"function","name":"read","description":"Read a file","parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false},"strict":true}],"reasoning":{"effort":"medium","summary":"auto"},"include":["reasoning.encrypted_content"],"input":[{"role":"user","content":"Read src/main.rs and tell me what it prints."}]}
```

Response (pretty-printed by us). The tool call is a separate `function_call` output item, and `arguments` is a JSON **string**:

```json
{
  "id": "resp_c01",
  "object": "response",
  "created_at": 1794074970,
  "status": "completed",
  "access_programs": null,
  "background": false,
  "completed_at": 1794074972,
  "content_filters": [
    {
      "blocked": false,
      "source_type": "prompt",
      "content_filter_raw": [],
      "content_filter_results": {
        "hate": {
          "filtered": false,
          "severity": "safe"
        },
        "sexual": {
          "filtered": false,
          "severity": "safe"
        },
        "violence": {
          "filtered": false,
          "severity": "safe"
        },
        "self_harm": {
          "filtered": false,
          "severity": "safe"
        },
        "jailbreak": {
          "detected": false,
          "filtered": false
        }
      },
      "content_filter_offsets": {
        "start_offset": 0,
        "end_offset": 77,
        "check_offset": 0
      }
    }
  ],
  "error": null,
  "frequency_penalty": 0.0,
  "incomplete_details": null,
  "instructions": null,
  "max_output_tokens": null,
  "max_tool_calls": null,
  "model": "gpt-5-mini",
  "moderation": null,
  "output": [
    {
      "id": "rs_c01",
      "type": "reasoning",
      "content": [],
      "encrypted_content": "ENCRYPTED_REASONING_PLACEHOLDER_c01",
      "summary": [
        {
          "type": "summary_text",
          "text": "**Reading file using tools**\n\nI see that I have access to tools for reading files, specifically using functions.read for the file path src/main.rs. Given that there's only one file to handle, it makes sense to use this function directly instead of multi_tool_use.parallel. So, I'll go ahead and call functions.read to retrieve the contents of that file. This should streamline the process nicely!"
        }
      ]
    },
    {
      "id": "fc_c01",
      "type": "function_call",
      "status": "completed",
      "arguments": "{\"path\":\"src/main.rs\"}",
      "call_id": "call_c01",
      "name": "read"
    }
  ],
  "parallel_tool_calls": true,
  "presence_penalty": 0.0,
  "previous_response_id": null,
  "prompt_cache_key": null,
  "prompt_cache_retention": "in_memory",
  "reasoning": {
    "context": "current_turn",
    "effort": "medium",
    "mode": "standard",
    "summary": "detailed"
  },
  "safety_identifier": null,
  "service_tier": "default",
  "store": false,
  "temperature": 1.0,
  "text": {
    "format": {
      "type": "text"
    },
    "verbosity": "medium"
  },
  "tool_choice": "auto",
  "tool_usage": {
    "image_gen": {
      "input_tokens": 0,
      "input_tokens_details": {
        "image_tokens": 0,
        "text_tokens": 0
      },
      "output_tokens": 0,
      "output_tokens_details": {
        "image_tokens": 0,
        "text_tokens": 0
      },
      "total_tokens": 0
    },
    "web_search": {
      "num_requests": 0
    }
  },
  "tools": [
    {
      "type": "function",
      "description": "Read a file",
      "name": "read",
      "output_schema": null,
      "parameters": {
        "type": "object",
        "properties": {
          "path": {
            "type": "string"
          }
        },
        "required": [
          "path"
        ],
        "additionalProperties": false
      },
      "strict": true
    }
  ],
  "top_logprobs": 0,
  "top_p": 1.0,
  "truncation": "disabled",
  "usage": {
    "input_tokens": 50,
    "input_tokens_details": {
      "cache_write_tokens": 0,
      "cached_tokens": 0
    },
    "output_tokens": 66,
    "output_tokens_details": {
      "reasoning_tokens": 0
    },
    "total_tokens": 116
  },
  "user": null,
  "metadata": {}
}
```

## Transcript 4: streamed function call (SSE)

Recorded on 2026-11-09, with the same request as transcript 3 but streamed, with `reasoning.effort` `low` and no `summary`. The request has one tool spec, `read`.

Request:

```json
{"model":"gpt-5-mini","input":"Read src/main.rs and tell me what it prints.","stream":true,"store":false,"tools":[{"type":"function","name":"read","description":"Read a file","parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false},"strict":true}],"reasoning":{"effort":"low"},"include":["reasoning.encrypted_content"]}
```

Notes:
- 15 events, each `event:` + `data:` + a blank line. LF only, no `[DONE]` sentinel. The stream ends after `response.completed`. As a fixture file, the bytes are exactly the content of the block below, ending with `\n\n` after the last `data:` line.
- Because no `summary` was requested, there are no `reasoning_summary_*` events. The reasoning item is `rs_d01` (`output_index` 0): only `output_item.added` and `output_item.done`, no deltas.
- The tool call is a separate `function_call` item, `fc_d01` (`output_index` 1). Its life cycle:
  1. `response.output_item.added`: `name` and `call_id` are known, `arguments` is `""`, `status` is `in_progress`.
  2. 7 × `response.function_call_arguments.delta`: pieces of the `arguments` string (`{"`, `path`, `":"`, `src`, `/main`, `.rs`, `"}`), cut at arbitrary places. Each has `item_id`, `output_index` and `obfuscation`.
  3. `response.function_call_arguments.done`: the whole `arguments` string, `item_id`, `output_index`. No `name`.
  4. `response.output_item.done`: the whole item with `status` `completed` and the full `arguments` (`{"path":"src/main.rs"}`), `name` and `call_id`.
- The 7 deltas concatenate to exactly `arguments` in `function_call_arguments.done` and in `output_item.done`. `arguments` is a JSON **string**, not an object. A single delta is not valid JSON.
- This recording has one tool call. Several calls in one response (`parallel_tool_calls` is `true` by default) were not recorded.
- `encrypted_content` differs between `output_item.added`, `output_item.done` and `response.completed` (placeholders `_d01`, `_d02`, `_d03`); the one to keep is in `output_item.done`.
- Usage in `response.completed`: `input_tokens` 50, `output_tokens` 48, `output_tokens_details.reasoning_tokens` 0.

```text
event: response.created
data: {"type":"response.created","response":{"id":"resp_d01","object":"response","created_at":1794243416,"status":"in_progress","access_programs":null,"background":false,"completed_at":null,"content_filters":null,"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":null,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"low","mode":"standard","summary":null},"safety_identifier":null,"service_tier":"auto","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[{"type":"function","description":"Read a file","name":"read","output_schema":null,"parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false},"strict":true}],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":null,"user":null,"metadata":{}},"sequence_number":0}

event: response.in_progress
data: {"type":"response.in_progress","response":{"id":"resp_d01","object":"response","created_at":1794243416,"status":"in_progress","access_programs":null,"background":false,"completed_at":null,"content_filters":null,"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":null,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"low","mode":"standard","summary":null},"safety_identifier":null,"service_tier":"auto","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[{"type":"function","description":"Read a file","name":"read","output_schema":null,"parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false},"strict":true}],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":null,"user":null,"metadata":{}},"sequence_number":1}

event: response.output_item.added
data: {"type":"response.output_item.added","item":{"id":"rs_d01","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_d01","summary":[]},"output_index":0,"sequence_number":2}

event: response.output_item.done
data: {"type":"response.output_item.done","item":{"id":"rs_d01","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_d02","summary":[]},"output_index":0,"sequence_number":3}

event: response.output_item.added
data: {"type":"response.output_item.added","item":{"id":"fc_d01","type":"function_call","status":"in_progress","arguments":"","call_id":"call_d01","name":"read"},"output_index":1,"sequence_number":4}

event: response.function_call_arguments.delta
data: {"type":"response.function_call_arguments.delta","delta":"{\"","item_id":"fc_d01","obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":5}

event: response.function_call_arguments.delta
data: {"type":"response.function_call_arguments.delta","delta":"path","item_id":"fc_d01","obfuscation":"xxxxxxxxxxxx","output_index":1,"sequence_number":6}

event: response.function_call_arguments.delta
data: {"type":"response.function_call_arguments.delta","delta":"\":\"","item_id":"fc_d01","obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":7}

event: response.function_call_arguments.delta
data: {"type":"response.function_call_arguments.delta","delta":"src","item_id":"fc_d01","obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":8}

event: response.function_call_arguments.delta
data: {"type":"response.function_call_arguments.delta","delta":"/main","item_id":"fc_d01","obfuscation":"xxxxxxxxxxx","output_index":1,"sequence_number":9}

event: response.function_call_arguments.delta
data: {"type":"response.function_call_arguments.delta","delta":".rs","item_id":"fc_d01","obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":10}

event: response.function_call_arguments.delta
data: {"type":"response.function_call_arguments.delta","delta":"\"}","item_id":"fc_d01","obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":11}

event: response.function_call_arguments.done
data: {"type":"response.function_call_arguments.done","arguments":"{\"path\":\"src/main.rs\"}","item_id":"fc_d01","output_index":1,"sequence_number":12}

event: response.output_item.done
data: {"type":"response.output_item.done","item":{"id":"fc_d01","type":"function_call","status":"completed","arguments":"{\"path\":\"src/main.rs\"}","call_id":"call_d01","name":"read"},"output_index":1,"sequence_number":13}

event: response.completed
data: {"type":"response.completed","response":{"id":"resp_d01","object":"response","created_at":1794243416,"status":"completed","access_programs":null,"background":false,"completed_at":1794243418,"content_filters":[{"blocked":false,"source_type":"completion","content_filter_raw":[],"content_filter_results":{"protected_material_code":{"detected":false,"filtered":false},"protected_material_text":{"detected":false,"filtered":false},"hate":{"filtered":false,"severity":"safe"},"sexual":{"filtered":false,"severity":"safe"},"violence":{"filtered":false,"severity":"safe"},"self_harm":{"filtered":false,"severity":"safe"}},"content_filter_offsets":{"start_offset":0,"end_offset":124,"check_offset":0}}],"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":null,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[{"id":"rs_d01","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_d03","summary":[]},{"id":"fc_d01","type":"function_call","status":"completed","arguments":"{\"path\":\"src/main.rs\"}","call_id":"call_d01","name":"read"}],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"low","mode":"standard","summary":null},"safety_identifier":null,"service_tier":"default","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[{"type":"function","description":"Read a file","name":"read","output_schema":null,"parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false},"strict":true}],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":{"input_tokens":50,"input_tokens_details":{"cache_write_tokens":0,"cached_tokens":0},"output_tokens":48,"output_tokens_details":{"reasoning_tokens":0},"total_tokens":98},"user":null,"metadata":{}},"sequence_number":14}

```

## Transcript 5: output limit hit before any text (SSE)

Recorded on 2026-11-30: the request of transcript 1 with `max_output_tokens` 16.

Request:

```json
{"model":"gpt-5-mini","input":"Ile to 17*23?","stream":true,"store":false,"max_output_tokens":16,"reasoning":{"effort":"low","summary":"auto"},"include":["reasoning.encrypted_content"]}
```

Notes:
- 5 events, each `event:` + `data:` + a blank line. LF only, no `[DONE]` sentinel. HTTP status 200. The stream ends after `response.incomplete`; there is no `response.completed`. As a fixture file, the bytes are exactly the content of the block below, ending with `\n\n` after the last `data:` line.
- The only output item is the reasoning item `rs_e01`, with `summary: []`. There are no `reasoning_summary_*` events, no message item and no text deltas, even though `summary: "auto"` was requested.
- `response.incomplete`: `status` `incomplete`, `incomplete_details` `{"reason":"max_output_tokens"}`, `completed_at` `null`, `error` `null`.
- Usage in `response.incomplete`: `input_tokens` 14, `output_tokens` **0**, `reasoning_tokens` 0, although the limit (16) was hit.
- `encrypted_content` differs between `output_item.added`, `output_item.done` and `response.incomplete` (placeholders `_e01`, `_e02`, `_e03`).

```text
event: response.created
data: {"type":"response.created","response":{"id":"resp_e01","object":"response","created_at":1796061316,"status":"in_progress","access_programs":null,"background":false,"completed_at":null,"content_filters":null,"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":16,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"low","mode":"standard","summary":"detailed"},"safety_identifier":null,"service_tier":"auto","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":null,"user":null,"metadata":{}},"sequence_number":0}

event: response.in_progress
data: {"type":"response.in_progress","response":{"id":"resp_e01","object":"response","created_at":1796061316,"status":"in_progress","access_programs":null,"background":false,"completed_at":null,"content_filters":null,"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":16,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"low","mode":"standard","summary":"detailed"},"safety_identifier":null,"service_tier":"auto","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":null,"user":null,"metadata":{}},"sequence_number":1}

event: response.output_item.added
data: {"type":"response.output_item.added","item":{"id":"rs_e01","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_e01","summary":[]},"output_index":0,"sequence_number":2}

event: response.output_item.done
data: {"type":"response.output_item.done","item":{"id":"rs_e01","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_e02","summary":[]},"output_index":0,"sequence_number":3}

event: response.incomplete
data: {"type":"response.incomplete","response":{"id":"resp_e01","object":"response","created_at":1796061316,"status":"incomplete","access_programs":null,"background":false,"completed_at":null,"content_filters":[{"blocked":false,"source_type":"prompt","content_filter_raw":[],"content_filter_results":{"hate":{"filtered":false,"severity":"safe"},"sexual":{"filtered":false,"severity":"safe"},"violence":{"filtered":false,"severity":"safe"},"self_harm":{"filtered":false,"severity":"safe"},"jailbreak":{"detected":false,"filtered":false}},"content_filter_offsets":{"start_offset":0,"end_offset":1145,"check_offset":0}},{"blocked":false,"source_type":"completion","content_filter_raw":[],"content_filter_results":{"protected_material_text":{"detected":false,"filtered":false},"protected_material_code":{"detected":false,"filtered":false},"hate":{"filtered":false,"severity":"safe"},"sexual":{"filtered":false,"severity":"safe"},"violence":{"filtered":false,"severity":"safe"},"self_harm":{"filtered":false,"severity":"safe"}},"content_filter_offsets":{"start_offset":0,"end_offset":34,"check_offset":0}}],"error":null,"frequency_penalty":0.0,"incomplete_details":{"reason":"max_output_tokens"},"instructions":null,"max_output_tokens":16,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[{"id":"rs_e01","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_e03","summary":[]}],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"low","mode":"standard","summary":"detailed"},"safety_identifier":null,"service_tier":"default","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":{"input_tokens":14,"input_tokens_details":{"cache_write_tokens":0,"cached_tokens":0},"output_tokens":0,"output_tokens_details":{"reasoning_tokens":0},"total_tokens":14},"user":null,"metadata":{}},"sequence_number":4}

```

## Transcript 6: output limit hit in the middle of the text (SSE)

Recorded on 2026-11-30, with `reasoning.effort` `minimal`, no `summary` and `max_output_tokens` 40, so the limit cuts the answer text.

Request:

```json
{"model":"gpt-5-mini","input":"Ile to 17*23? Wyjaśnij krok po kroku.","stream":true,"store":false,"max_output_tokens":40,"reasoning":{"effort":"minimal"},"include":["reasoning.encrypted_content"]}
```

Notes:
- 30 events, each `event:` + `data:` + a blank line. LF only, no `[DONE]` sentinel. HTTP status 200. The stream ends after `response.incomplete`; there is no `response.completed`. As a fixture file, the bytes are exactly the content of the block below, ending with `\n\n` after the last `data:` line.
- Output items: `rs_f01` (reasoning, `summary: []`) and `msg_f01` (message). The message has the same life cycle as in transcript 1: `output_item.added`, `content_part.added`, deltas, `output_text.done`, `content_part.done`, `output_item.done`.
- The 20 `response.output_text.delta` deltas concatenate to exactly the `text` in `output_text.done`: `17 * 23 = 391\n\nWyjaśnienie krok po kroku (sposób tradycyj`. The text stops mid-word. Nothing in the deltas or in `output_text.done` says it was cut.
- The cut shows in `output_item.done` of `msg_f01`, whose `status` is `incomplete` (not `completed`), and in `response.incomplete`: `incomplete_details` `{"reason":"max_output_tokens"}`, `completed_at` `null`.
- Usage in `response.incomplete`: `input_tokens` 23, `output_tokens` 40, `reasoning_tokens` 0.
- `encrypted_content` differs between `output_item.added`, `output_item.done` and `response.incomplete` (placeholders `_f01`, `_f02`, `_f03`).

```text
event: response.created
data: {"type":"response.created","response":{"id":"resp_f01","object":"response","created_at":1796061406,"status":"in_progress","access_programs":null,"background":false,"completed_at":null,"content_filters":null,"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":40,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"minimal","mode":"standard","summary":null},"safety_identifier":null,"service_tier":"auto","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":null,"user":null,"metadata":{}},"sequence_number":0}

event: response.in_progress
data: {"type":"response.in_progress","response":{"id":"resp_f01","object":"response","created_at":1796061406,"status":"in_progress","access_programs":null,"background":false,"completed_at":null,"content_filters":null,"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":40,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"minimal","mode":"standard","summary":null},"safety_identifier":null,"service_tier":"auto","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":null,"user":null,"metadata":{}},"sequence_number":1}

event: response.output_item.added
data: {"type":"response.output_item.added","item":{"id":"rs_f01","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_f01","summary":[]},"output_index":0,"sequence_number":2}

event: response.output_item.done
data: {"type":"response.output_item.done","item":{"id":"rs_f01","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_f02","summary":[]},"output_index":0,"sequence_number":3}

event: response.output_item.added
data: {"type":"response.output_item.added","item":{"id":"msg_f01","type":"message","status":"in_progress","content":[],"role":"assistant"},"output_index":1,"sequence_number":4}

event: response.content_part.added
data: {"type":"response.content_part.added","content_index":0,"item_id":"msg_f01","output_index":1,"part":{"type":"output_text","annotations":[],"logprobs":[],"text":""},"sequence_number":5}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"17","item_id":"msg_f01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":6}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" *","item_id":"msg_f01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":7}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" ","item_id":"msg_f01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":8}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"23","item_id":"msg_f01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":9}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" =","item_id":"msg_f01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":10}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" ","item_id":"msg_f01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":11}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"391","item_id":"msg_f01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":12}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"\n\n","item_id":"msg_f01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":13}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"Wy","item_id":"msg_f01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":14}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"ja","item_id":"msg_f01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":15}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"ś","item_id":"msg_f01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":16}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"nienie","item_id":"msg_f01","logprobs":[],"obfuscation":"xxxxxxxxxx","output_index":1,"sequence_number":17}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" krok","item_id":"msg_f01","logprobs":[],"obfuscation":"xxxxxxxxxxx","output_index":1,"sequence_number":18}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" po","item_id":"msg_f01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":19}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" kro","item_id":"msg_f01","logprobs":[],"obfuscation":"xxxxxxxxxxxx","output_index":1,"sequence_number":20}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"ku","item_id":"msg_f01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":21}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" (s","item_id":"msg_f01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":22}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"posób","item_id":"msg_f01","logprobs":[],"obfuscation":"xxxxxxxxxxx","output_index":1,"sequence_number":23}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" trady","item_id":"msg_f01","logprobs":[],"obfuscation":"xxxxxxxxxx","output_index":1,"sequence_number":24}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"cyj","item_id":"msg_f01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":25}

event: response.output_text.done
data: {"type":"response.output_text.done","content_index":0,"item_id":"msg_f01","logprobs":[],"output_index":1,"sequence_number":26,"text":"17 * 23 = 391\n\nWyjaśnienie krok po kroku (sposób tradycyj"}

event: response.content_part.done
data: {"type":"response.content_part.done","content_index":0,"item_id":"msg_f01","output_index":1,"part":{"type":"output_text","annotations":[],"logprobs":[],"text":"17 * 23 = 391\n\nWyjaśnienie krok po kroku (sposób tradycyj"},"sequence_number":27}

event: response.output_item.done
data: {"type":"response.output_item.done","item":{"id":"msg_f01","type":"message","status":"incomplete","content":[{"type":"output_text","annotations":[],"logprobs":[],"text":"17 * 23 = 391\n\nWyjaśnienie krok po kroku (sposób tradycyj"}],"role":"assistant"},"output_index":1,"sequence_number":28}

event: response.incomplete
data: {"type":"response.incomplete","response":{"id":"resp_f01","object":"response","created_at":1796061406,"status":"incomplete","access_programs":null,"background":false,"completed_at":null,"content_filters":[{"blocked":false,"source_type":"prompt","content_filter_raw":[],"content_filter_results":{"hate":{"filtered":false,"severity":"safe"},"sexual":{"filtered":false,"severity":"safe"},"violence":{"filtered":false,"severity":"safe"},"self_harm":{"filtered":false,"severity":"safe"},"jailbreak":{"detected":false,"filtered":false}},"content_filter_offsets":{"start_offset":0,"end_offset":1169,"check_offset":0}},{"blocked":false,"source_type":"completion","content_filter_raw":[],"content_filter_results":{"protected_material_text":{"detected":false,"filtered":false},"protected_material_code":{"detected":false,"filtered":false},"hate":{"filtered":false,"severity":"safe"},"sexual":{"filtered":false,"severity":"safe"},"violence":{"filtered":false,"severity":"safe"},"self_harm":{"filtered":false,"severity":"safe"}},"content_filter_offsets":{"start_offset":0,"end_offset":82,"check_offset":0}}],"error":null,"frequency_penalty":0.0,"incomplete_details":{"reason":"max_output_tokens"},"instructions":null,"max_output_tokens":40,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[{"id":"rs_f01","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_f03","summary":[]},{"id":"msg_f01","type":"message","status":"incomplete","content":[{"type":"output_text","annotations":[],"logprobs":[],"text":"17 * 23 = 391\n\nWyjaśnienie krok po kroku (sposób tradycyj"}],"role":"assistant"}],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"minimal","mode":"standard","summary":null},"safety_identifier":null,"service_tier":"default","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":{"input_tokens":23,"input_tokens_details":{"cache_write_tokens":0,"cached_tokens":0},"output_tokens":40,"output_tokens_details":{"reasoning_tokens":0},"total_tokens":63},"user":null,"metadata":{}},"sequence_number":29}

```

## Experiments: sending history back

### Which input shapes are accepted

The history `[user, reasoning, assistant, user]` was built from transcript 2 and sent back in several shapes:

| Variant | Shape | Result |
|---|---|---|
| A | items exactly as returned (with `id`, `status`, …) | 200 |
| B | reasoning `{type, summary, encrypted_content}` without `id`; assistant `{role:"assistant", content:"<text>"}` | 200 |
| C | as B, with `summary: []` | 200 |
| D | reasoning `{type, encrypted_content}` with **no** `summary` field | **400** `Missing required parameter: 'input[1].summary'.` |
| E | assistant as `{type:"message", role:"assistant", content:[{type:"output_text", text}]}`, no `id` | 200 |
| F | no reasoning item at all | 200 |

Conclusions: ids are optional, `summary` is required but may be `[]`, and user/assistant messages may use the short `{role, content: "<string>"}` form.

### Reasoning is used only within the current turn

- Across user messages (variants A/B/C vs F): `input_tokens` was **45** with and without the reasoning item, so reasoning from before the last user message is ignored. Asked which number it had "picked", the model either said it hadn't picked one or answered with a different random number each time.
- Within a tool loop, history `[user, reasoning, function_call, function_call_output]` built from transcript 3, with `function_call_output` = `fn main() {\n    println!("Hello, world!");\n}\n`:
  - with the reasoning item: `input_tokens` **135**,
  - without it: **88**.
  
  So reasoning is used between tool calls.
- Sending the same reasoning item with its original summary vs `summary: []`: `input_tokens` **141** vs **141**. The summary text isn't part of the model's input.

### Not verified

- A request with `reasoning: {effort}` and **no** `summary` field. Expected: no summary is generated.
- Error events from Azure. None were recorded. See the next section.

## Error event shapes (from Codex tests, not recorded)

We have no recorded errors from Azure. The following `response.failed` payloads come from the unit tests of `openai/codex` (`codex-rs/codex-api/src/sse/responses.rs`), with ids replaced. Each is sent as `event: response.failed\ndata: <json>\n\n`.

```json
{"type":"response.failed","sequence_number":3,"response":{"id":"resp_codex01","object":"response","created_at":1755041560,"status":"failed","background":false,"error":{"code":"rate_limit_exceeded","message":"Rate limit reached for gpt-5.1 in organization org-AAA on tokens per min (TPM): Limit 30000, Used 22999, Requested 12528. Please try again in 11.054s. Visit https://platform.openai.com/account/rate-limits to learn more."}, "usage":null,"user":null,"metadata":{}}}
{"type":"response.failed","sequence_number":3,"response":{"id":"resp_codex01","object":"response","created_at":1759510079,"status":"failed","background":false,"error":{"code":"context_length_exceeded","message":"Your input exceeds the context window of this model. Please adjust your input and try again."},"usage":null,"user":null,"metadata":{}}}
{"type":"response.failed","sequence_number":3,"response":{"id":"resp_codex02","object":"response","created_at":1759771626,"status":"failed","background":false,"error":{"code":"insufficient_quota","message":"You exceeded your current quota, please check your plan and billing details. For more information on this error, read the docs: https://platform.openai.com/docs/guides/error-codes/api-errors."},"incomplete_details":null}}
```

`response.incomplete` from Azure is recorded in transcripts 5 and 6. The Codex test shape, abbreviated: the reason is in `response.incomplete_details.reason`, e.g. `"max_output_tokens"` or `"content_filter"`.

```json
{"type":"response.incomplete","response":{"id":"resp_codex03","incomplete_details":{"reason":"max_output_tokens"},"output":[]}}
```
