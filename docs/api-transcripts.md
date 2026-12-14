# API transcripts: OpenAI Responses API on Azure

Real requests and responses recorded against our Azure OpenAI deployment (`gpt-5-mini`), while designing the provider (spec: issue #3). Transcripts 1–3 and the experiments are from 2026-11-07; later transcripts give their own date. Use them as the source for test fixtures. They also record what we verified about the API.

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
- The response has two output items: `rs_a01` (reasoning) and `msg_a01` (assistant message). The 24 `response.output_text.delta` deltas concatenate to exactly the `text` of `msg_a01` in `response.output_item.done`: `17 × 23 = 391.\n\n(17×20 = 340; 17×3 = 51; 340 + 51 = 391)`.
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
- This recording has one tool call. Several calls in one response (`parallel_tool_calls` is `true` by default) are in transcript 7.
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

## Transcript 7: two function calls in one response (SSE)

Recorded on 2026-11-30. The request has one tool spec, `read`, the same as in transcripts 3 and 4.

Request:

```json
{"model":"gpt-5-mini","input":"Read src/main.rs and src/lib.rs and tell me what they do.","stream":true,"store":false,"tools":[{"type":"function","name":"read","description":"Read a file","parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false},"strict":true}],"reasoning":{"effort":"low"},"include":["reasoning.encrypted_content"]}
```

Notes:
- 13 events. LF only, no `[DONE]` sentinel. The stream ends after `response.completed`. As a fixture file, the bytes are exactly the content of the block below.
- Output items: `rs_g01` (reasoning, `output_index` 0), then two `function_call` items: `fc_g01` (`output_index` 1, `src/main.rs`) and `fc_g02` (`output_index` 2, `src/lib.rs`), each with its own `call_id` (`call_g01`, `call_g02`).
- The calls come one after the other, not interleaved: all events of `fc_g01` (`output_item.added`, delta, `function_call_arguments.done`, `output_item.done`) come before `output_item.added` of `fc_g02`.
- Here each call has **one** `function_call_arguments.delta` with the whole `arguments` string. In transcripts 4, 8 and 9 the same arguments come in 7 pieces. Both must work.
- Usage in `response.completed`: `input_tokens` 54, `output_tokens` 134, `reasoning_tokens` 64.
- `encrypted_content` placeholders: `_g01` (`added`), `_g02` (`done`), `_g03` (`response.completed`).

```text
event: response.created
data: {"type":"response.created","response":{"id":"resp_g01","object":"response","created_at":1796061705,"status":"in_progress","access_programs":null,"background":false,"completed_at":null,"content_filters":null,"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":null,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"low","mode":"standard","summary":null},"safety_identifier":null,"service_tier":"auto","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[{"type":"function","description":"Read a file","name":"read","output_schema":null,"parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false},"strict":true}],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":null,"user":null,"metadata":{}},"sequence_number":0}

event: response.in_progress
data: {"type":"response.in_progress","response":{"id":"resp_g01","object":"response","created_at":1796061705,"status":"in_progress","access_programs":null,"background":false,"completed_at":null,"content_filters":null,"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":null,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"low","mode":"standard","summary":null},"safety_identifier":null,"service_tier":"auto","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[{"type":"function","description":"Read a file","name":"read","output_schema":null,"parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false},"strict":true}],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":null,"user":null,"metadata":{}},"sequence_number":1}

event: response.output_item.added
data: {"type":"response.output_item.added","item":{"id":"rs_g01","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_g01","summary":[]},"output_index":0,"sequence_number":2}

event: response.output_item.done
data: {"type":"response.output_item.done","item":{"id":"rs_g01","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_g02","summary":[]},"output_index":0,"sequence_number":3}

event: response.output_item.added
data: {"type":"response.output_item.added","item":{"id":"fc_g01","type":"function_call","status":"in_progress","arguments":"","call_id":"call_g01","name":"read"},"output_index":1,"sequence_number":4}

event: response.function_call_arguments.delta
data: {"type":"response.function_call_arguments.delta","delta":"{\"path\":\"src/main.rs\"}","item_id":"fc_g01","obfuscation":"xxxxxxxxxx","output_index":1,"sequence_number":5}

event: response.function_call_arguments.done
data: {"type":"response.function_call_arguments.done","arguments":"{\"path\":\"src/main.rs\"}","item_id":"fc_g01","output_index":1,"sequence_number":6}

event: response.output_item.done
data: {"type":"response.output_item.done","item":{"id":"fc_g01","type":"function_call","status":"completed","arguments":"{\"path\":\"src/main.rs\"}","call_id":"call_g01","name":"read"},"output_index":1,"sequence_number":7}

event: response.output_item.added
data: {"type":"response.output_item.added","item":{"id":"fc_g02","type":"function_call","status":"in_progress","arguments":"","call_id":"call_g02","name":"read"},"output_index":2,"sequence_number":8}

event: response.function_call_arguments.delta
data: {"type":"response.function_call_arguments.delta","delta":"{\"path\":\"src/lib.rs\"}","item_id":"fc_g02","obfuscation":"xxxxxxxxxxx","output_index":2,"sequence_number":9}

event: response.function_call_arguments.done
data: {"type":"response.function_call_arguments.done","arguments":"{\"path\":\"src/lib.rs\"}","item_id":"fc_g02","output_index":2,"sequence_number":10}

event: response.output_item.done
data: {"type":"response.output_item.done","item":{"id":"fc_g02","type":"function_call","status":"completed","arguments":"{\"path\":\"src/lib.rs\"}","call_id":"call_g02","name":"read"},"output_index":2,"sequence_number":11}

event: response.completed
data: {"type":"response.completed","response":{"id":"resp_g01","object":"response","created_at":1796061705,"status":"completed","access_programs":null,"background":false,"completed_at":1796061707,"content_filters":[{"blocked":false,"source_type":"prompt","content_filter_raw":[],"content_filter_results":{"hate":{"filtered":false,"severity":"safe"},"sexual":{"filtered":false,"severity":"safe"},"violence":{"filtered":false,"severity":"safe"},"self_harm":{"filtered":false,"severity":"safe"},"jailbreak":{"detected":false,"filtered":false}},"content_filter_offsets":{"start_offset":0,"end_offset":90,"check_offset":0}},{"blocked":false,"source_type":"completion","content_filter_raw":[],"content_filter_results":{"protected_material_code":{"detected":false,"filtered":false},"protected_material_text":{"detected":false,"filtered":false},"hate":{"filtered":false,"severity":"safe"},"sexual":{"filtered":false,"severity":"safe"},"violence":{"filtered":false,"severity":"safe"},"self_harm":{"filtered":false,"severity":"safe"}},"content_filter_offsets":{"start_offset":0,"end_offset":540,"check_offset":0}}],"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":null,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[{"id":"rs_g01","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_g03","summary":[]},{"id":"fc_g01","type":"function_call","status":"completed","arguments":"{\"path\":\"src/main.rs\"}","call_id":"call_g01","name":"read"},{"id":"fc_g02","type":"function_call","status":"completed","arguments":"{\"path\":\"src/lib.rs\"}","call_id":"call_g02","name":"read"}],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"low","mode":"standard","summary":null},"safety_identifier":null,"service_tier":"default","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[{"type":"function","description":"Read a file","name":"read","output_schema":null,"parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false},"strict":true}],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":{"input_tokens":54,"input_tokens_details":{"cache_write_tokens":0,"cached_tokens":0},"output_tokens":134,"output_tokens_details":{"reasoning_tokens":64},"total_tokens":188},"user":null,"metadata":{}},"sequence_number":12}

```

## Transcript 8: text, then a function call (SSE)

Recorded on 2026-11-30. The prompt asks the model to say what it will do before it reads the file. The request has one tool spec, `read`, the same as in transcripts 3 and 4.

Request:

```json
{"model":"gpt-5-mini","input":"First tell me in one short sentence what you are going to do, then read src/main.rs.","stream":true,"store":false,"tools":[{"type":"function","name":"read","description":"Read a file","parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false},"strict":true}],"reasoning":{"effort":"low"},"include":["reasoning.encrypted_content"]}
```

Notes:
- 34 events. LF only, no `[DONE]` sentinel. The stream ends after `response.completed`. As a fixture file, the bytes are exactly the content of the block below.
- Output items in order: `rs_h01` (reasoning, `output_index` 0), `msg_h01` (message, `output_index` 1), `fc_h01` (function call, `output_index` 2). The message is finished (`output_item.done`, `status` `completed`) before the function call starts.
- The 14 `response.output_text.delta` deltas concatenate to exactly the text in `output_text.done`: `I will read the file src/main.rs and then report its contents.`
- The function call has 7 `function_call_arguments.delta` deltas, as in transcript 4.
- Usage in `response.completed`: `input_tokens` 59, `output_tokens` 106, `reasoning_tokens` 64.
- `encrypted_content` placeholders: `_h01` (`added`), `_h02` (`done`), `_h03` (`response.completed`).

```text
event: response.created
data: {"type":"response.created","response":{"id":"resp_h01","object":"response","created_at":1796061707,"status":"in_progress","access_programs":null,"background":false,"completed_at":null,"content_filters":null,"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":null,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"low","mode":"standard","summary":null},"safety_identifier":null,"service_tier":"auto","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[{"type":"function","description":"Read a file","name":"read","output_schema":null,"parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false},"strict":true}],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":null,"user":null,"metadata":{}},"sequence_number":0}

event: response.in_progress
data: {"type":"response.in_progress","response":{"id":"resp_h01","object":"response","created_at":1796061707,"status":"in_progress","access_programs":null,"background":false,"completed_at":null,"content_filters":null,"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":null,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"low","mode":"standard","summary":null},"safety_identifier":null,"service_tier":"auto","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[{"type":"function","description":"Read a file","name":"read","output_schema":null,"parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false},"strict":true}],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":null,"user":null,"metadata":{}},"sequence_number":1}

event: response.output_item.added
data: {"type":"response.output_item.added","item":{"id":"rs_h01","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_h01","summary":[]},"output_index":0,"sequence_number":2}

event: response.output_item.done
data: {"type":"response.output_item.done","item":{"id":"rs_h01","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_h02","summary":[]},"output_index":0,"sequence_number":3}

event: response.output_item.added
data: {"type":"response.output_item.added","item":{"id":"msg_h01","type":"message","status":"in_progress","content":[],"role":"assistant"},"output_index":1,"sequence_number":4}

event: response.content_part.added
data: {"type":"response.content_part.added","content_index":0,"item_id":"msg_h01","output_index":1,"part":{"type":"output_text","annotations":[],"logprobs":[],"text":""},"sequence_number":5}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"I","item_id":"msg_h01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":6}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" will","item_id":"msg_h01","logprobs":[],"obfuscation":"xxxxxxxxxxx","output_index":1,"sequence_number":7}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" read","item_id":"msg_h01","logprobs":[],"obfuscation":"xxxxxxxxxxx","output_index":1,"sequence_number":8}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" the","item_id":"msg_h01","logprobs":[],"obfuscation":"xxxxxxxxxxxx","output_index":1,"sequence_number":9}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" file","item_id":"msg_h01","logprobs":[],"obfuscation":"xxxxxxxxxxx","output_index":1,"sequence_number":10}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" src","item_id":"msg_h01","logprobs":[],"obfuscation":"xxxxxxxxxxxx","output_index":1,"sequence_number":11}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"/main","item_id":"msg_h01","logprobs":[],"obfuscation":"xxxxxxxxxxx","output_index":1,"sequence_number":12}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":".rs","item_id":"msg_h01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":13}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" and","item_id":"msg_h01","logprobs":[],"obfuscation":"xxxxxxxxxxxx","output_index":1,"sequence_number":14}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" then","item_id":"msg_h01","logprobs":[],"obfuscation":"xxxxxxxxxxx","output_index":1,"sequence_number":15}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" report","item_id":"msg_h01","logprobs":[],"obfuscation":"xxxxxxxxx","output_index":1,"sequence_number":16}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" its","item_id":"msg_h01","logprobs":[],"obfuscation":"xxxxxxxxxxxx","output_index":1,"sequence_number":17}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" contents","item_id":"msg_h01","logprobs":[],"obfuscation":"xxxxxxx","output_index":1,"sequence_number":18}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":".","item_id":"msg_h01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":19}

event: response.output_text.done
data: {"type":"response.output_text.done","content_index":0,"item_id":"msg_h01","logprobs":[],"output_index":1,"sequence_number":20,"text":"I will read the file src/main.rs and then report its contents."}

event: response.content_part.done
data: {"type":"response.content_part.done","content_index":0,"item_id":"msg_h01","output_index":1,"part":{"type":"output_text","annotations":[],"logprobs":[],"text":"I will read the file src/main.rs and then report its contents."},"sequence_number":21}

event: response.output_item.done
data: {"type":"response.output_item.done","item":{"id":"msg_h01","type":"message","status":"completed","content":[{"type":"output_text","annotations":[],"logprobs":[],"text":"I will read the file src/main.rs and then report its contents."}],"role":"assistant"},"output_index":1,"sequence_number":22}

event: response.output_item.added
data: {"type":"response.output_item.added","item":{"id":"fc_h01","type":"function_call","status":"in_progress","arguments":"","call_id":"call_h01","name":"read"},"output_index":2,"sequence_number":23}

event: response.function_call_arguments.delta
data: {"type":"response.function_call_arguments.delta","delta":"{\"","item_id":"fc_h01","obfuscation":"xxxxxxxxxxxxxx","output_index":2,"sequence_number":24}

event: response.function_call_arguments.delta
data: {"type":"response.function_call_arguments.delta","delta":"path","item_id":"fc_h01","obfuscation":"xxxxxxxxxxxx","output_index":2,"sequence_number":25}

event: response.function_call_arguments.delta
data: {"type":"response.function_call_arguments.delta","delta":"\":\"","item_id":"fc_h01","obfuscation":"xxxxxxxxxxxxx","output_index":2,"sequence_number":26}

event: response.function_call_arguments.delta
data: {"type":"response.function_call_arguments.delta","delta":"src","item_id":"fc_h01","obfuscation":"xxxxxxxxxxxxx","output_index":2,"sequence_number":27}

event: response.function_call_arguments.delta
data: {"type":"response.function_call_arguments.delta","delta":"/main","item_id":"fc_h01","obfuscation":"xxxxxxxxxxx","output_index":2,"sequence_number":28}

event: response.function_call_arguments.delta
data: {"type":"response.function_call_arguments.delta","delta":".rs","item_id":"fc_h01","obfuscation":"xxxxxxxxxxxxx","output_index":2,"sequence_number":29}

event: response.function_call_arguments.delta
data: {"type":"response.function_call_arguments.delta","delta":"\"}","item_id":"fc_h01","obfuscation":"xxxxxxxxxxxxxx","output_index":2,"sequence_number":30}

event: response.function_call_arguments.done
data: {"type":"response.function_call_arguments.done","arguments":"{\"path\":\"src/main.rs\"}","item_id":"fc_h01","output_index":2,"sequence_number":31}

event: response.output_item.done
data: {"type":"response.output_item.done","item":{"id":"fc_h01","type":"function_call","status":"completed","arguments":"{\"path\":\"src/main.rs\"}","call_id":"call_h01","name":"read"},"output_index":2,"sequence_number":32}

event: response.completed
data: {"type":"response.completed","response":{"id":"resp_h01","object":"response","created_at":1796061707,"status":"completed","access_programs":null,"background":false,"completed_at":1796061708,"content_filters":[{"blocked":false,"source_type":"prompt","content_filter_raw":[],"content_filter_results":{"hate":{"filtered":false,"severity":"safe"},"sexual":{"filtered":false,"severity":"safe"},"violence":{"filtered":false,"severity":"safe"},"self_harm":{"filtered":false,"severity":"safe"},"jailbreak":{"detected":false,"filtered":false}},"content_filter_offsets":{"start_offset":0,"end_offset":117,"check_offset":0}},{"blocked":false,"source_type":"completion","content_filter_raw":[],"content_filter_results":{"protected_material_code":{"detected":false,"filtered":false},"protected_material_text":{"detected":false,"filtered":false},"hate":{"filtered":false,"severity":"safe"},"sexual":{"filtered":false,"severity":"safe"},"violence":{"filtered":false,"severity":"safe"},"self_harm":{"filtered":false,"severity":"safe"}},"content_filter_offsets":{"start_offset":0,"end_offset":385,"check_offset":0}}],"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":null,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[{"id":"rs_h01","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_h03","summary":[]},{"id":"msg_h01","type":"message","status":"completed","content":[{"type":"output_text","annotations":[],"logprobs":[],"text":"I will read the file src/main.rs and then report its contents."}],"role":"assistant"},{"id":"fc_h01","type":"function_call","status":"completed","arguments":"{\"path\":\"src/main.rs\"}","call_id":"call_h01","name":"read"}],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"low","mode":"standard","summary":null},"safety_identifier":null,"service_tier":"default","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[{"type":"function","description":"Read a file","name":"read","output_schema":null,"parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false},"strict":true}],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":{"input_tokens":59,"input_tokens_details":{"cache_write_tokens":0,"cached_tokens":0},"output_tokens":106,"output_tokens_details":{"reasoning_tokens":64},"total_tokens":165},"user":null,"metadata":{}},"sequence_number":33}

```

## Transcript 9: a whole tool loop, two requests (SSE)

Recorded on 2026-11-30: the request of transcript 4, then a second request that sends back the reasoning item, the function call and its output. The ids and placeholders are shared by both requests, so the history in request 2 points at the items of response 1. The request has one tool spec, `read`, the same as in transcripts 3 and 4.

Request 1:

```json
{"model":"gpt-5-mini","input":"Read src/main.rs and tell me what it prints.","stream":true,"store":false,"tools":[{"type":"function","name":"read","description":"Read a file","parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false},"strict":true}],"reasoning":{"effort":"low"},"include":["reasoning.encrypted_content"]}
```

Notes on response 1:
- 15 events, the same shape as transcript 4: `rs_i01` (reasoning), then `fc_i01` with 7 argument deltas, `arguments` `{"path":"src/main.rs"}`, `call_id` `call_i01`.
- Usage: `input_tokens` 50, `output_tokens` 46, `reasoning_tokens` 0.
- `encrypted_content` placeholders: `_i01` (`added`), `_i02` (`done`), `_i03` (`response.completed`). Request 2 sends back `_i02`, the one from `output_item.done`.

Response 1:

```text
event: response.created
data: {"type":"response.created","response":{"id":"resp_i01","object":"response","created_at":1796061715,"status":"in_progress","access_programs":null,"background":false,"completed_at":null,"content_filters":null,"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":null,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"low","mode":"standard","summary":null},"safety_identifier":null,"service_tier":"auto","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[{"type":"function","description":"Read a file","name":"read","output_schema":null,"parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false},"strict":true}],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":null,"user":null,"metadata":{}},"sequence_number":0}

event: response.in_progress
data: {"type":"response.in_progress","response":{"id":"resp_i01","object":"response","created_at":1796061715,"status":"in_progress","access_programs":null,"background":false,"completed_at":null,"content_filters":null,"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":null,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"low","mode":"standard","summary":null},"safety_identifier":null,"service_tier":"auto","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[{"type":"function","description":"Read a file","name":"read","output_schema":null,"parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false},"strict":true}],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":null,"user":null,"metadata":{}},"sequence_number":1}

event: response.output_item.added
data: {"type":"response.output_item.added","item":{"id":"rs_i01","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_i01","summary":[]},"output_index":0,"sequence_number":2}

event: response.output_item.done
data: {"type":"response.output_item.done","item":{"id":"rs_i01","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_i02","summary":[]},"output_index":0,"sequence_number":3}

event: response.output_item.added
data: {"type":"response.output_item.added","item":{"id":"fc_i01","type":"function_call","status":"in_progress","arguments":"","call_id":"call_i01","name":"read"},"output_index":1,"sequence_number":4}

event: response.function_call_arguments.delta
data: {"type":"response.function_call_arguments.delta","delta":"{\"","item_id":"fc_i01","obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":5}

event: response.function_call_arguments.delta
data: {"type":"response.function_call_arguments.delta","delta":"path","item_id":"fc_i01","obfuscation":"xxxxxxxxxxxx","output_index":1,"sequence_number":6}

event: response.function_call_arguments.delta
data: {"type":"response.function_call_arguments.delta","delta":"\":\"","item_id":"fc_i01","obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":7}

event: response.function_call_arguments.delta
data: {"type":"response.function_call_arguments.delta","delta":"src","item_id":"fc_i01","obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":8}

event: response.function_call_arguments.delta
data: {"type":"response.function_call_arguments.delta","delta":"/main","item_id":"fc_i01","obfuscation":"xxxxxxxxxxx","output_index":1,"sequence_number":9}

event: response.function_call_arguments.delta
data: {"type":"response.function_call_arguments.delta","delta":".rs","item_id":"fc_i01","obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":10}

event: response.function_call_arguments.delta
data: {"type":"response.function_call_arguments.delta","delta":"\"}","item_id":"fc_i01","obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":11}

event: response.function_call_arguments.done
data: {"type":"response.function_call_arguments.done","arguments":"{\"path\":\"src/main.rs\"}","item_id":"fc_i01","output_index":1,"sequence_number":12}

event: response.output_item.done
data: {"type":"response.output_item.done","item":{"id":"fc_i01","type":"function_call","status":"completed","arguments":"{\"path\":\"src/main.rs\"}","call_id":"call_i01","name":"read"},"output_index":1,"sequence_number":13}

event: response.completed
data: {"type":"response.completed","response":{"id":"resp_i01","object":"response","created_at":1796061715,"status":"completed","access_programs":null,"background":false,"completed_at":1796061716,"content_filters":[{"blocked":false,"source_type":"prompt","content_filter_raw":[],"content_filter_results":{"hate":{"filtered":false,"severity":"safe"},"sexual":{"filtered":false,"severity":"safe"},"violence":{"filtered":false,"severity":"safe"},"self_harm":{"filtered":false,"severity":"safe"},"jailbreak":{"detected":false,"filtered":false}},"content_filter_offsets":{"start_offset":0,"end_offset":77,"check_offset":0}},{"blocked":false,"source_type":"completion","content_filter_raw":[],"content_filter_results":{"protected_material_code":{"detected":false,"filtered":false},"protected_material_text":{"detected":false,"filtered":false},"hate":{"filtered":false,"severity":"safe"},"sexual":{"filtered":false,"severity":"safe"},"violence":{"filtered":false,"severity":"safe"},"self_harm":{"filtered":false,"severity":"safe"}},"content_filter_offsets":{"start_offset":0,"end_offset":124,"check_offset":0}}],"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":null,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[{"id":"rs_i01","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_i03","summary":[]},{"id":"fc_i01","type":"function_call","status":"completed","arguments":"{\"path\":\"src/main.rs\"}","call_id":"call_i01","name":"read"}],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"low","mode":"standard","summary":null},"safety_identifier":null,"service_tier":"default","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[{"type":"function","description":"Read a file","name":"read","output_schema":null,"parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false},"strict":true}],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":{"input_tokens":50,"input_tokens_details":{"cache_write_tokens":0,"cached_tokens":0},"output_tokens":46,"output_tokens_details":{"reasoning_tokens":0},"total_tokens":96},"user":null,"metadata":{}},"sequence_number":14}

```

Request 2. The input has the short shapes from the experiments below: the reasoning item without `id` and with `summary: []`, the function call without `id` and `status`, and `function_call_output` with the same `call_id`. `output` is a plain string, the file content.

```json
{"model":"gpt-5-mini","stream":true,"store":false,"tools":[{"type":"function","name":"read","description":"Read a file","parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false},"strict":true}],"reasoning":{"effort":"low"},"include":["reasoning.encrypted_content"],"input":[{"role":"user","content":"Read src/main.rs and tell me what it prints."},{"type":"reasoning","summary":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_i02"},{"type":"function_call","call_id":"call_i01","name":"read","arguments":"{\"path\":\"src/main.rs\"}"},{"type":"function_call_output","call_id":"call_i01","output":"fn main() {\n    println!(\"Hello, world!\");\n}\n"}]}
```

Notes on response 2:
- 28 events. Output items: `rs_i02` (a new reasoning item, `summary: []`) and `msg_i01` (message).
- The 18 `response.output_text.delta` deltas concatenate to exactly the text in `output_text.done`: `The program prints:\n\nHello, world!\n\n(with a trailing newline, as println! adds one)`.
- Usage: `input_tokens` 115, `output_tokens` 42, `reasoning_tokens` 0.
- `encrypted_content` placeholders: `_i04` (`added`), `_i05` (`done`), `_i06` (`response.completed`).

Response 2:

```text
event: response.created
data: {"type":"response.created","response":{"id":"resp_i02","object":"response","created_at":1796061771,"status":"in_progress","access_programs":null,"background":false,"completed_at":null,"content_filters":null,"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":null,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"low","mode":"standard","summary":null},"safety_identifier":null,"service_tier":"auto","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[{"type":"function","description":"Read a file","name":"read","output_schema":null,"parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false},"strict":true}],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":null,"user":null,"metadata":{}},"sequence_number":0}

event: response.in_progress
data: {"type":"response.in_progress","response":{"id":"resp_i02","object":"response","created_at":1796061771,"status":"in_progress","access_programs":null,"background":false,"completed_at":null,"content_filters":null,"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":null,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"low","mode":"standard","summary":null},"safety_identifier":null,"service_tier":"auto","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[{"type":"function","description":"Read a file","name":"read","output_schema":null,"parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false},"strict":true}],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":null,"user":null,"metadata":{}},"sequence_number":1}

event: response.output_item.added
data: {"type":"response.output_item.added","item":{"id":"rs_i02","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_i04","summary":[]},"output_index":0,"sequence_number":2}

event: response.output_item.done
data: {"type":"response.output_item.done","item":{"id":"rs_i02","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_i05","summary":[]},"output_index":0,"sequence_number":3}

event: response.output_item.added
data: {"type":"response.output_item.added","item":{"id":"msg_i01","type":"message","status":"in_progress","content":[],"role":"assistant"},"output_index":1,"sequence_number":4}

event: response.content_part.added
data: {"type":"response.content_part.added","content_index":0,"item_id":"msg_i01","output_index":1,"part":{"type":"output_text","annotations":[],"logprobs":[],"text":""},"sequence_number":5}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"The","item_id":"msg_i01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":6}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" program","item_id":"msg_i01","logprobs":[],"obfuscation":"xxxxxxxx","output_index":1,"sequence_number":7}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" prints","item_id":"msg_i01","logprobs":[],"obfuscation":"xxxxxxxxx","output_index":1,"sequence_number":8}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":":\n\n","item_id":"msg_i01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":9}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"Hello","item_id":"msg_i01","logprobs":[],"obfuscation":"xxxxxxxxxxx","output_index":1,"sequence_number":10}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":",","item_id":"msg_i01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":11}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" world","item_id":"msg_i01","logprobs":[],"obfuscation":"xxxxxxxxxx","output_index":1,"sequence_number":12}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"!\n\n","item_id":"msg_i01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":13}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"(with","item_id":"msg_i01","logprobs":[],"obfuscation":"xxxxxxxxxxx","output_index":1,"sequence_number":14}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" a","item_id":"msg_i01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":15}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" trailing","item_id":"msg_i01","logprobs":[],"obfuscation":"xxxxxxx","output_index":1,"sequence_number":16}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" newline","item_id":"msg_i01","logprobs":[],"obfuscation":"xxxxxxxx","output_index":1,"sequence_number":17}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":",","item_id":"msg_i01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":18}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" as","item_id":"msg_i01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":19}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" println","item_id":"msg_i01","logprobs":[],"obfuscation":"xxxxxxxx","output_index":1,"sequence_number":20}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"!","item_id":"msg_i01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":21}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" adds one","item_id":"msg_i01","logprobs":[],"obfuscation":"xxxxxxx","output_index":1,"sequence_number":22}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":")","item_id":"msg_i01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":23}

event: response.output_text.done
data: {"type":"response.output_text.done","content_index":0,"item_id":"msg_i01","logprobs":[],"output_index":1,"sequence_number":24,"text":"The program prints:\n\nHello, world!\n\n(with a trailing newline, as println! adds one)"}

event: response.content_part.done
data: {"type":"response.content_part.done","content_index":0,"item_id":"msg_i01","output_index":1,"part":{"type":"output_text","annotations":[],"logprobs":[],"text":"The program prints:\n\nHello, world!\n\n(with a trailing newline, as println! adds one)"},"sequence_number":25}

event: response.output_item.done
data: {"type":"response.output_item.done","item":{"id":"msg_i01","type":"message","status":"completed","content":[{"type":"output_text","annotations":[],"logprobs":[],"text":"The program prints:\n\nHello, world!\n\n(with a trailing newline, as println! adds one)"}],"role":"assistant"},"output_index":1,"sequence_number":26}

event: response.completed
data: {"type":"response.completed","response":{"id":"resp_i02","object":"response","created_at":1796061771,"status":"completed","access_programs":null,"background":false,"completed_at":1796061772,"content_filters":[{"blocked":false,"source_type":"prompt","content_filter_raw":[],"content_filter_results":{"hate":{"filtered":false,"severity":"safe"},"sexual":{"filtered":false,"severity":"safe"},"violence":{"filtered":false,"severity":"safe"},"self_harm":{"filtered":false,"severity":"safe"},"jailbreak":{"detected":false,"filtered":false}},"content_filter_offsets":{"start_offset":0,"end_offset":300,"check_offset":0}},{"blocked":false,"source_type":"completion","content_filter_raw":[],"content_filter_results":{"protected_material_code":{"detected":false,"filtered":false},"protected_material_text":{"detected":false,"filtered":false},"hate":{"filtered":false,"severity":"safe"},"sexual":{"filtered":false,"severity":"safe"},"violence":{"filtered":false,"severity":"safe"},"self_harm":{"filtered":false,"severity":"safe"}},"content_filter_offsets":{"start_offset":0,"end_offset":140,"check_offset":0}}],"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":null,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[{"id":"rs_i02","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_i06","summary":[]},{"id":"msg_i01","type":"message","status":"completed","content":[{"type":"output_text","annotations":[],"logprobs":[],"text":"The program prints:\n\nHello, world!\n\n(with a trailing newline, as println! adds one)"}],"role":"assistant"}],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"low","mode":"standard","summary":null},"safety_identifier":null,"service_tier":"default","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[{"type":"function","description":"Read a file","name":"read","output_schema":null,"parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"],"additionalProperties":false},"strict":true}],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":{"input_tokens":115,"input_tokens_details":{"cache_write_tokens":0,"cached_tokens":0},"output_tokens":42,"output_tokens_details":{"reasoning_tokens":0},"total_tokens":157},"user":null,"metadata":{}},"sequence_number":27}

```

## Transcript 10: unknown model (HTTP 404)

Recorded on 2026-11-30: the request of transcript 1 with `"model":"nie-ma-takiego"`.

Notes:
- HTTP status **404**, before any stream. The body is JSON, pretty-printed with 2-space indents and no trailing newline. The response has **no** `Content-Type` header (it is sent with `Transfer-Encoding: chunked`).
- `error.code` is `DeploymentNotFound` (Azure-specific, CamelCase); `error.type` is `invalid_request_error`. There is no `param` field.

```json
{
  "error": {
    "type": "invalid_request_error",
    "code": "DeploymentNotFound",
    "message": "The API deployment for this resource does not exist. If you created the deployment within the last 5 minutes, please wait a moment and try again."
  }
}
```

## Transcript 11: invalid parameter (HTTP 400)

Recorded on 2026-11-30: the request of transcript 1 with `"reasoning":{"effort":"huge","summary":"auto"}`.

Notes:
- HTTP status **400**, before any stream, with `Content-Type: application/json`. The body is pretty-printed with 2-space indents and no trailing newline.
- The fields come in a different order than in the 404 body (`message` first), and here `param` is set (`reasoning.effort`) and `error.code` is `invalid_value`.
- The message lists the supported `reasoning.effort` values for this deployment: `none`, `minimal`, `low`, `medium`, `high`, `xhigh`, `max`.

```json
{
  "error": {
    "message": "Invalid value: 'huge'. Supported values are: 'none', 'minimal', 'low', 'medium', 'high', 'xhigh', and 'max'.",
    "type": "invalid_request_error",
    "param": "reasoning.effort",
    "code": "invalid_value"
  }
}
```

## Transcript 12: long markdown answer (SSE)

Recorded on 2026-11-30, for manual runs of the TUI: a longer answer with lists, a table and code blocks.

Request:

```json
{"model":"gpt-5-mini","input":"Wyjaśnij, jak działa ownership i borrowing w Ruście. Użyj nagłówków, listy punktowanej, jednej tabeli i dwóch krótkich bloków kodu w Rust. Około 400 słów.","stream":true,"store":false,"reasoning":{"effort":"low","summary":"auto"},"include":["reasoning.encrypted_content"]}
```

Notes:
- 106 events. LF only, no `[DONE]` sentinel. The stream ends after `response.completed`. As a fixture file, the bytes are exactly the content of the block below.
- Output items: `rs_l01` (reasoning) and `msg_l01` (message).
- **No reasoning summary**, although `summary: "auto"` was requested and `reasoning_tokens` is 192: no `reasoning_summary_*` events, and `summary` is `[]`. In transcript 1 the same settings gave a summary. So `summary: "auto"` doesn't guarantee one.
- The 96 `response.output_text.delta` deltas concatenate to exactly the text in `output_text.done` (2365 characters). The text has bullet lists, two ` ```rust ` code blocks and a table, but **no `#` headings**: the prompt asked for headings and the model wrote them as plain lines.
- Usage in `response.completed`: `input_tokens` 56, `output_tokens` 906, `reasoning_tokens` 192.
- `encrypted_content` placeholders: `_l01` (`added`), `_l02` (`done`), `_l03` (`response.completed`).

```text
event: response.created
data: {"type":"response.created","response":{"id":"resp_l01","object":"response","created_at":1796061889,"status":"in_progress","access_programs":null,"background":false,"completed_at":null,"content_filters":null,"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":null,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"low","mode":"standard","summary":"detailed"},"safety_identifier":null,"service_tier":"auto","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":null,"user":null,"metadata":{}},"sequence_number":0}

event: response.in_progress
data: {"type":"response.in_progress","response":{"id":"resp_l01","object":"response","created_at":1796061889,"status":"in_progress","access_programs":null,"background":false,"completed_at":null,"content_filters":null,"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":null,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"low","mode":"standard","summary":"detailed"},"safety_identifier":null,"service_tier":"auto","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":null,"user":null,"metadata":{}},"sequence_number":1}

event: response.output_item.added
data: {"type":"response.output_item.added","item":{"id":"rs_l01","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_l01","summary":[]},"output_index":0,"sequence_number":2}

event: response.output_item.done
data: {"type":"response.output_item.done","item":{"id":"rs_l01","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_l02","summary":[]},"output_index":0,"sequence_number":3}

event: response.output_item.added
data: {"type":"response.output_item.added","item":{"id":"msg_l01","type":"message","status":"in_progress","content":[],"role":"assistant"},"output_index":1,"sequence_number":4}

event: response.content_part.added
data: {"type":"response.content_part.added","content_index":0,"item_id":"msg_l01","output_index":1,"part":{"type":"output_text","annotations":[],"logprobs":[],"text":""},"sequence_number":5}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"W","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":6}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"łas","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":7}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"ność","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxx","output_index":1,"sequence_number":8}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" (","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":9}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"ownership","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxx","output_index":1,"sequence_number":10}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":")\n","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":11}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"-","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":12}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" W","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":13}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" Rust","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxx","output_index":1,"sequence_number":14}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" każdy","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxx","output_index":1,"sequence_number":15}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" warto","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxx","output_index":1,"sequence_number":16}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"ść","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":17}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" ma","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":18}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" dokład","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxx","output_index":1,"sequence_number":19}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"nie","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":20}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" jed","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxx","output_index":1,"sequence_number":21}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"nego wła","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxx","output_index":1,"sequence_number":22}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"ścic","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxx","output_index":1,"sequence_number":23}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"iela (","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxx","output_index":1,"sequence_number":24}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"ownera","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxx","output_index":1,"sequence_number":25}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"), zm","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxx","output_index":1,"sequence_number":26}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"ienną","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxx","output_index":1,"sequence_number":27}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":", która","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxx","output_index":1,"sequence_number":28}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" jest odpowiedzial","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":29}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"na za zw","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxx","output_index":1,"sequence_number":30}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"olnienie zas","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxx","output_index":1,"sequence_number":31}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"obów.\n","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxx","output_index":1,"sequence_number":32}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"- Gdy","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxx","output_index":1,"sequence_number":33}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" właściciel","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxx","output_index":1,"sequence_number":34}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" wychodzi poza zakres","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxx","output_index":1,"sequence_number":35}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" (scope), warto","item_id":"msg_l01","logprobs":[],"obfuscation":"x","output_index":1,"sequence_number":36}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"ść jest automaty","item_id":"msg_l01","logprobs":[],"obfuscation":"","output_index":1,"sequence_number":37}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"cznie zwalniana","item_id":"msg_l01","logprobs":[],"obfuscation":"x","output_index":1,"sequence_number":38}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" (drop).\n- Pr","item_id":"msg_l01","logprobs":[],"obfuscation":"xxx","output_index":1,"sequence_number":39}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"zeniesienie własności","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxx","output_index":1,"sequence_number":40}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" (move) powoduje,","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":41}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" że poprzed","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxx","output_index":1,"sequence_number":42}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"nia zmienna nie może już","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxx","output_index":1,"sequence_number":43}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" być używana (kompilator","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxx","output_index":1,"sequence_number":44}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" zg","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":45}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"łosi błąd).\n\nPo","item_id":"msg_l01","logprobs":[],"obfuscation":"x","output_index":1,"sequence_number":46}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"życzanie (borrowing)\n-","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxx","output_index":1,"sequence_number":47}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" Rust pozwala na pożyczanie refer","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":48}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"encji do wartości zamiast przenoszenia","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxx","output_index":1,"sequence_number":49}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" własności.\n- Są dwa","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxx","output_index":1,"sequence_number":50}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" rodzaje pożyczania: niemutujące (&","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":51}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"T) i mutujące","item_id":"msg_l01","logprobs":[],"obfuscation":"xxx","output_index":1,"sequence_number":52}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" (&mut T).\n- W czasie działania programu można mieć","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":53}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" wiele niemutujących","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxx","output_index":1,"sequence_number":54}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" referencji do tej samej wartości, ale tylko jedną","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":55}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" mutującą","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxx","output_index":1,"sequence_number":56}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" i żadnych niemutujących równocześnie","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxx","output_index":1,"sequence_number":57}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" z mutującą.\n","item_id":"msg_l01","logprobs":[],"obfuscation":"xxx","output_index":1,"sequence_number":58}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"- System pożyczek jest sprawdzany w czasie kompil","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":59}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"acji (","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxx","output_index":1,"sequence_number":60}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"borrow checker), co zapobiega wielu klasom błęd","item_id":"msg_l01","logprobs":[],"obfuscation":"x","output_index":1,"sequence_number":61}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"ów (data","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxx","output_index":1,"sequence_number":62}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" races, dangling pointers).\n\nZasady klucz","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxx","output_index":1,"sequence_number":63}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"owe (skrót)\n","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxx","output_index":1,"sequence_number":64}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"- Każda wartość ma jednego właścic","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":65}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"iela.\n- Move — przeniesienie własności bez kopi","item_id":"msg_l01","logprobs":[],"obfuscation":"x","output_index":1,"sequence_number":66}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"owania dla typów niekopiowalnych.\n- Borrow","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxx","output_index":1,"sequence_number":67}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" — przekazanie referencji bez zmiany właściciela","item_id":"msg_l01","logprobs":[],"obfuscation":"","output_index":1,"sequence_number":68}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":".\n- Tylko jedna mutująca referencja w d","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxx","output_index":1,"sequence_number":69}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"anym czasie lub wiele niemutujących.\n\nPrzykłady\n\n","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":70}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"Przykład 1: move (przeniesienie włas","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxx","output_index":1,"sequence_number":71}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"ności)\n```rust\nfn main() {\n    let s","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxx","output_index":1,"sequence_number":72}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"1 = String::from(\"hello\");\n    let s2 =","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxx","output_index":1,"sequence_number":73}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" s1; // s1 zostaje przeniesione","item_id":"msg_l01","logprobs":[],"obfuscation":"x","output_index":1,"sequence_number":74}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" do s2\n    // println!(\"{}\", s1); //","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxx","output_index":1,"sequence_number":75}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" błąd: użycie po przeniesieniu\n","item_id":"msg_l01","logprobs":[],"obfuscation":"x","output_index":1,"sequence_number":76}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"    println!(\"{}\", s2);\n}\n```\n\n","item_id":"msg_l01","logprobs":[],"obfuscation":"x","output_index":1,"sequence_number":77}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"Przykład 2: borrowing (pożyczanie) mut","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxx","output_index":1,"sequence_number":78}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"owalne vs niemutowalne\n```rust\nfn","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":79}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" main() {\n    let mut s = String::from(\"hi","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxx","output_index":1,"sequence_number":80}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"\");\n    let r1 = &s; // niemutujące","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":81}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" pożyczanie\n    let r2 = &s; //","item_id":"msg_l01","logprobs":[],"obfuscation":"x","output_index":1,"sequence_number":82}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" kolejne niemutujące ok\n    println!(\"{} {}\", r","item_id":"msg_l01","logprobs":[],"obfuscation":"x","output_index":1,"sequence_number":83}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"1, r2);\n    let r3 = &mut s","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxx","output_index":1,"sequence_number":84}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"; // błąd gdy r1/r2 byłyby","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxx","output_index":1,"sequence_number":85}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" użyte dalej równocześnie\n    r3.push_str","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxx","output_index":1,"sequence_number":86}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"(\" there\");\n    println!(\"{}\", r3);\n}\n```\n\nTabela","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":87}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" podsumowująca\n\n| Koncept        | Co wym","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxx","output_index":1,"sequence_number":88}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"usza / efekt                             |\n|----------------|--------------------------------------------------|\n|","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":89}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" Ownership      | Jeden właściciel; drop gdy poza","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":90}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" zakresem         |\n| Move           |","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxx","output_index":1,"sequence_number":91}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" Przeniesienie własności; stara","item_id":"msg_l01","logprobs":[],"obfuscation":"x","output_index":1,"sequence_number":92}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" zmienna nieużywalna|\n| Borrow (&T)","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":93}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"    | Wiele niemutujących referencji jednocześnie","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":94}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"      |\n| Borrow (&mut)  |","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxx","output_index":1,"sequence_number":95}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" Jedna mutująca referencja, żad","item_id":"msg_l01","logprobs":[],"obfuscation":"x","output_index":1,"sequence_number":96}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"nych niemutujących  |\n\nWnioski\n- Ownership + borrowing","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxx","output_index":1,"sequence_number":97}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" to model zarządzania pamięcią bez garbage collectora.\n-","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxx","output_index":1,"sequence_number":98}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" Dzięki regułom kompilator zapewnia bezpieczeństwo i","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxx","output_index":1,"sequence_number":99}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" brak wycieków/dangling pointerów przy zachowaniu","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":100}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" wydajności.","item_id":"msg_l01","logprobs":[],"obfuscation":"xxxx","output_index":1,"sequence_number":101}

event: response.output_text.done
data: {"type":"response.output_text.done","content_index":0,"item_id":"msg_l01","logprobs":[],"output_index":1,"sequence_number":102,"text":"Własność (ownership)\n- W Rust każdy wartość ma dokładnie jednego właściciela (ownera), zmienną, która jest odpowiedzialna za zwolnienie zasobów.\n- Gdy właściciel wychodzi poza zakres (scope), wartość jest automatycznie zwalniana (drop).\n- Przeniesienie własności (move) powoduje, że poprzednia zmienna nie może już być używana (kompilator zgłosi błąd).\n\nPożyczanie (borrowing)\n- Rust pozwala na pożyczanie referencji do wartości zamiast przenoszenia własności.\n- Są dwa rodzaje pożyczania: niemutujące (&T) i mutujące (&mut T).\n- W czasie działania programu można mieć wiele niemutujących referencji do tej samej wartości, ale tylko jedną mutującą i żadnych niemutujących równocześnie z mutującą.\n- System pożyczek jest sprawdzany w czasie kompilacji (borrow checker), co zapobiega wielu klasom błędów (data races, dangling pointers).\n\nZasady kluczowe (skrót)\n- Każda wartość ma jednego właściciela.\n- Move — przeniesienie własności bez kopiowania dla typów niekopiowalnych.\n- Borrow — przekazanie referencji bez zmiany właściciela.\n- Tylko jedna mutująca referencja w danym czasie lub wiele niemutujących.\n\nPrzykłady\n\nPrzykład 1: move (przeniesienie własności)\n```rust\nfn main() {\n    let s1 = String::from(\"hello\");\n    let s2 = s1; // s1 zostaje przeniesione do s2\n    // println!(\"{}\", s1); // błąd: użycie po przeniesieniu\n    println!(\"{}\", s2);\n}\n```\n\nPrzykład 2: borrowing (pożyczanie) mutowalne vs niemutowalne\n```rust\nfn main() {\n    let mut s = String::from(\"hi\");\n    let r1 = &s; // niemutujące pożyczanie\n    let r2 = &s; // kolejne niemutujące ok\n    println!(\"{} {}\", r1, r2);\n    let r3 = &mut s; // błąd gdy r1/r2 byłyby użyte dalej równocześnie\n    r3.push_str(\" there\");\n    println!(\"{}\", r3);\n}\n```\n\nTabela podsumowująca\n\n| Koncept        | Co wymusza / efekt                             |\n|----------------|--------------------------------------------------|\n| Ownership      | Jeden właściciel; drop gdy poza zakresem         |\n| Move           | Przeniesienie własności; stara zmienna nieużywalna|\n| Borrow (&T)    | Wiele niemutujących referencji jednocześnie      |\n| Borrow (&mut)  | Jedna mutująca referencja, żadnych niemutujących  |\n\nWnioski\n- Ownership + borrowing to model zarządzania pamięcią bez garbage collectora.\n- Dzięki regułom kompilator zapewnia bezpieczeństwo i brak wycieków/dangling pointerów przy zachowaniu wydajności."}

event: response.content_part.done
data: {"type":"response.content_part.done","content_index":0,"item_id":"msg_l01","output_index":1,"part":{"type":"output_text","annotations":[],"logprobs":[],"text":"Własność (ownership)\n- W Rust każdy wartość ma dokładnie jednego właściciela (ownera), zmienną, która jest odpowiedzialna za zwolnienie zasobów.\n- Gdy właściciel wychodzi poza zakres (scope), wartość jest automatycznie zwalniana (drop).\n- Przeniesienie własności (move) powoduje, że poprzednia zmienna nie może już być używana (kompilator zgłosi błąd).\n\nPożyczanie (borrowing)\n- Rust pozwala na pożyczanie referencji do wartości zamiast przenoszenia własności.\n- Są dwa rodzaje pożyczania: niemutujące (&T) i mutujące (&mut T).\n- W czasie działania programu można mieć wiele niemutujących referencji do tej samej wartości, ale tylko jedną mutującą i żadnych niemutujących równocześnie z mutującą.\n- System pożyczek jest sprawdzany w czasie kompilacji (borrow checker), co zapobiega wielu klasom błędów (data races, dangling pointers).\n\nZasady kluczowe (skrót)\n- Każda wartość ma jednego właściciela.\n- Move — przeniesienie własności bez kopiowania dla typów niekopiowalnych.\n- Borrow — przekazanie referencji bez zmiany właściciela.\n- Tylko jedna mutująca referencja w danym czasie lub wiele niemutujących.\n\nPrzykłady\n\nPrzykład 1: move (przeniesienie własności)\n```rust\nfn main() {\n    let s1 = String::from(\"hello\");\n    let s2 = s1; // s1 zostaje przeniesione do s2\n    // println!(\"{}\", s1); // błąd: użycie po przeniesieniu\n    println!(\"{}\", s2);\n}\n```\n\nPrzykład 2: borrowing (pożyczanie) mutowalne vs niemutowalne\n```rust\nfn main() {\n    let mut s = String::from(\"hi\");\n    let r1 = &s; // niemutujące pożyczanie\n    let r2 = &s; // kolejne niemutujące ok\n    println!(\"{} {}\", r1, r2);\n    let r3 = &mut s; // błąd gdy r1/r2 byłyby użyte dalej równocześnie\n    r3.push_str(\" there\");\n    println!(\"{}\", r3);\n}\n```\n\nTabela podsumowująca\n\n| Koncept        | Co wymusza / efekt                             |\n|----------------|--------------------------------------------------|\n| Ownership      | Jeden właściciel; drop gdy poza zakresem         |\n| Move           | Przeniesienie własności; stara zmienna nieużywalna|\n| Borrow (&T)    | Wiele niemutujących referencji jednocześnie      |\n| Borrow (&mut)  | Jedna mutująca referencja, żadnych niemutujących  |\n\nWnioski\n- Ownership + borrowing to model zarządzania pamięcią bez garbage collectora.\n- Dzięki regułom kompilator zapewnia bezpieczeństwo i brak wycieków/dangling pointerów przy zachowaniu wydajności."},"sequence_number":103}

event: response.output_item.done
data: {"type":"response.output_item.done","item":{"id":"msg_l01","type":"message","status":"completed","content":[{"type":"output_text","annotations":[],"logprobs":[],"text":"Własność (ownership)\n- W Rust każdy wartość ma dokładnie jednego właściciela (ownera), zmienną, która jest odpowiedzialna za zwolnienie zasobów.\n- Gdy właściciel wychodzi poza zakres (scope), wartość jest automatycznie zwalniana (drop).\n- Przeniesienie własności (move) powoduje, że poprzednia zmienna nie może już być używana (kompilator zgłosi błąd).\n\nPożyczanie (borrowing)\n- Rust pozwala na pożyczanie referencji do wartości zamiast przenoszenia własności.\n- Są dwa rodzaje pożyczania: niemutujące (&T) i mutujące (&mut T).\n- W czasie działania programu można mieć wiele niemutujących referencji do tej samej wartości, ale tylko jedną mutującą i żadnych niemutujących równocześnie z mutującą.\n- System pożyczek jest sprawdzany w czasie kompilacji (borrow checker), co zapobiega wielu klasom błędów (data races, dangling pointers).\n\nZasady kluczowe (skrót)\n- Każda wartość ma jednego właściciela.\n- Move — przeniesienie własności bez kopiowania dla typów niekopiowalnych.\n- Borrow — przekazanie referencji bez zmiany właściciela.\n- Tylko jedna mutująca referencja w danym czasie lub wiele niemutujących.\n\nPrzykłady\n\nPrzykład 1: move (przeniesienie własności)\n```rust\nfn main() {\n    let s1 = String::from(\"hello\");\n    let s2 = s1; // s1 zostaje przeniesione do s2\n    // println!(\"{}\", s1); // błąd: użycie po przeniesieniu\n    println!(\"{}\", s2);\n}\n```\n\nPrzykład 2: borrowing (pożyczanie) mutowalne vs niemutowalne\n```rust\nfn main() {\n    let mut s = String::from(\"hi\");\n    let r1 = &s; // niemutujące pożyczanie\n    let r2 = &s; // kolejne niemutujące ok\n    println!(\"{} {}\", r1, r2);\n    let r3 = &mut s; // błąd gdy r1/r2 byłyby użyte dalej równocześnie\n    r3.push_str(\" there\");\n    println!(\"{}\", r3);\n}\n```\n\nTabela podsumowująca\n\n| Koncept        | Co wymusza / efekt                             |\n|----------------|--------------------------------------------------|\n| Ownership      | Jeden właściciel; drop gdy poza zakresem         |\n| Move           | Przeniesienie własności; stara zmienna nieużywalna|\n| Borrow (&T)    | Wiele niemutujących referencji jednocześnie      |\n| Borrow (&mut)  | Jedna mutująca referencja, żadnych niemutujących  |\n\nWnioski\n- Ownership + borrowing to model zarządzania pamięcią bez garbage collectora.\n- Dzięki regułom kompilator zapewnia bezpieczeństwo i brak wycieków/dangling pointerów przy zachowaniu wydajności."}],"role":"assistant"},"output_index":1,"sequence_number":104}

event: response.completed
data: {"type":"response.completed","response":{"id":"resp_l01","object":"response","created_at":1796061889,"status":"completed","access_programs":null,"background":false,"completed_at":1796061897,"content_filters":[{"blocked":false,"source_type":"prompt","content_filter_raw":[],"content_filter_results":{"hate":{"filtered":false,"severity":"safe"},"sexual":{"filtered":false,"severity":"safe"},"violence":{"filtered":false,"severity":"safe"},"self_harm":{"filtered":false,"severity":"safe"},"jailbreak":{"detected":false,"filtered":false}},"content_filter_offsets":{"start_offset":0,"end_offset":1286,"check_offset":0}},{"blocked":false,"source_type":"completion","content_filter_raw":[],"content_filter_results":{"protected_material_code":{"detected":false,"filtered":false},"protected_material_text":{"detected":false,"filtered":false},"hate":{"filtered":false,"severity":"safe"},"sexual":{"filtered":false,"severity":"safe"},"violence":{"filtered":false,"severity":"safe"},"self_harm":{"filtered":false,"severity":"safe"}},"content_filter_offsets":{"start_offset":0,"end_offset":3305,"check_offset":0}}],"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":null,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[{"id":"rs_l01","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_l03","summary":[]},{"id":"msg_l01","type":"message","status":"completed","content":[{"type":"output_text","annotations":[],"logprobs":[],"text":"Własność (ownership)\n- W Rust każdy wartość ma dokładnie jednego właściciela (ownera), zmienną, która jest odpowiedzialna za zwolnienie zasobów.\n- Gdy właściciel wychodzi poza zakres (scope), wartość jest automatycznie zwalniana (drop).\n- Przeniesienie własności (move) powoduje, że poprzednia zmienna nie może już być używana (kompilator zgłosi błąd).\n\nPożyczanie (borrowing)\n- Rust pozwala na pożyczanie referencji do wartości zamiast przenoszenia własności.\n- Są dwa rodzaje pożyczania: niemutujące (&T) i mutujące (&mut T).\n- W czasie działania programu można mieć wiele niemutujących referencji do tej samej wartości, ale tylko jedną mutującą i żadnych niemutujących równocześnie z mutującą.\n- System pożyczek jest sprawdzany w czasie kompilacji (borrow checker), co zapobiega wielu klasom błędów (data races, dangling pointers).\n\nZasady kluczowe (skrót)\n- Każda wartość ma jednego właściciela.\n- Move — przeniesienie własności bez kopiowania dla typów niekopiowalnych.\n- Borrow — przekazanie referencji bez zmiany właściciela.\n- Tylko jedna mutująca referencja w danym czasie lub wiele niemutujących.\n\nPrzykłady\n\nPrzykład 1: move (przeniesienie własności)\n```rust\nfn main() {\n    let s1 = String::from(\"hello\");\n    let s2 = s1; // s1 zostaje przeniesione do s2\n    // println!(\"{}\", s1); // błąd: użycie po przeniesieniu\n    println!(\"{}\", s2);\n}\n```\n\nPrzykład 2: borrowing (pożyczanie) mutowalne vs niemutowalne\n```rust\nfn main() {\n    let mut s = String::from(\"hi\");\n    let r1 = &s; // niemutujące pożyczanie\n    let r2 = &s; // kolejne niemutujące ok\n    println!(\"{} {}\", r1, r2);\n    let r3 = &mut s; // błąd gdy r1/r2 byłyby użyte dalej równocześnie\n    r3.push_str(\" there\");\n    println!(\"{}\", r3);\n}\n```\n\nTabela podsumowująca\n\n| Koncept        | Co wymusza / efekt                             |\n|----------------|--------------------------------------------------|\n| Ownership      | Jeden właściciel; drop gdy poza zakresem         |\n| Move           | Przeniesienie własności; stara zmienna nieużywalna|\n| Borrow (&T)    | Wiele niemutujących referencji jednocześnie      |\n| Borrow (&mut)  | Jedna mutująca referencja, żadnych niemutujących  |\n\nWnioski\n- Ownership + borrowing to model zarządzania pamięcią bez garbage collectora.\n- Dzięki regułom kompilator zapewnia bezpieczeństwo i brak wycieków/dangling pointerów przy zachowaniu wydajności."}],"role":"assistant"}],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"low","mode":"standard","summary":"detailed"},"safety_identifier":null,"service_tier":"default","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":{"input_tokens":56,"input_tokens_details":{"cache_write_tokens":0,"cached_tokens":0},"output_tokens":906,"output_tokens_details":{"reasoning_tokens":192},"total_tokens":962},"user":null,"metadata":{}},"sequence_number":105}

```

## Transcript 13: long markdown answer with a reasoning summary (SSE)

Recorded on 2026-11-30: transcript 12 again, with a prompt that asks for markdown with `##` headings, and `reasoning.effort` `medium`.

Request:

```json
{"model":"gpt-5-mini","input":"Wyjaśnij, jak działa ownership i borrowing w Ruście. Odpowiedz w markdownie: nagłówki ## dla sekcji, lista punktowana, jedna tabela i dwa krótkie bloki kodu ```rust. Około 400 słów.","stream":true,"store":false,"reasoning":{"effort":"medium","summary":"auto"},"include":["reasoning.encrypted_content"]}
```

Notes:
- 560 events. LF only, no `[DONE]` sentinel. The stream ends after `response.completed`. As a fixture file, the bytes are exactly the content of the block below.
- Output items: `rs_m01` (reasoning) and `msg_m01` (message).
- The reasoning summary has **3 parts** (`summary_index` 0, 1, 2), each with its own `reasoning_summary_part.added`, deltas (84, 146 and 228), `reasoning_summary_text.done` and `reasoning_summary_part.done`. The parts come one after the other. For each part, the deltas concatenate to exactly its text in `reasoning_summary_text.done`, and the 3 texts are the 3 entries of `summary` in `output_item.done` of `rs_m01`. Each part starts with a bold title, e.g. `**Drafting text with format**\n\n…`.
- The 83 `response.output_text.delta` deltas concatenate to exactly the text in `output_text.done` (2415 characters). It has 5 `##` headings, bullet lists, two ` ```rust ` code blocks and a table.
- Usage in `response.completed`: `input_tokens` 62, `output_tokens` 1536, `reasoning_tokens` 768.
- `encrypted_content` placeholders: `_m01` (`added`), `_m02` (`done`), `_m03` (`response.completed`).

```text
event: response.created
data: {"type":"response.created","response":{"id":"resp_m01","object":"response","created_at":1796062141,"status":"in_progress","access_programs":null,"background":false,"completed_at":null,"content_filters":null,"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":null,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"medium","mode":"standard","summary":"detailed"},"safety_identifier":null,"service_tier":"auto","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":null,"user":null,"metadata":{}},"sequence_number":0}

event: response.in_progress
data: {"type":"response.in_progress","response":{"id":"resp_m01","object":"response","created_at":1796062141,"status":"in_progress","access_programs":null,"background":false,"completed_at":null,"content_filters":null,"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":null,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"medium","mode":"standard","summary":"detailed"},"safety_identifier":null,"service_tier":"auto","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":null,"user":null,"metadata":{}},"sequence_number":1}

event: response.output_item.added
data: {"type":"response.output_item.added","item":{"id":"rs_m01","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_m01","summary":[]},"output_index":0,"sequence_number":2}

event: response.reasoning_summary_part.added
data: {"type":"response.reasoning_summary_part.added","item_id":"rs_m01","output_index":0,"part":{"type":"summary_text","text":""},"sequence_number":3,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"**Drafting text with format**\n\nI","item_id":"rs_m01","obfuscation":"","output_index":0,"sequence_number":4,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"’m","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":5,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" focusing","item_id":"rs_m01","obfuscation":"xxxxxxx","output_index":0,"sequence_number":6,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" on","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":7,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" writing","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":8,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" around","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":9,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" 400","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":10,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" words","item_id":"rs_m01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":11,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":",","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":12,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" aiming","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":13,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" for","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":14,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" clarity","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":15,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" with","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":16,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" bullet","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":17,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" points","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":18,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" and","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":19,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" a","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":20,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" table","item_id":"rs_m01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":21,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" in","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":22,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" markdown","item_id":"rs_m01","obfuscation":"xxxxxxx","output_index":0,"sequence_number":23,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":".","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":24,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" I","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":25,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" need","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":26,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" to","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":27,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" ensure","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":28,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" I","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":29,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" clearly","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":30,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" outline","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":31,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" key","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":32,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" points","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":33,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" and","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":34,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" rules","item_id":"rs_m01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":35,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" related","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":36,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" to","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":37,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" moves","item_id":"rs_m01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":38,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":",","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":39,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" ownership","item_id":"rs_m01","obfuscation":"xxxxxx","output_index":0,"sequence_number":40,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" transfer","item_id":"rs_m01","obfuscation":"xxxxxxx","output_index":0,"sequence_number":41,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":",","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":42,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" drop","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":43,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":",","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":44,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" and","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":45,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" borrowing","item_id":"rs_m01","obfuscation":"xxxxxx","output_index":0,"sequence_number":46,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" rules","item_id":"rs_m01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":47,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":".","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":48,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" I","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":49,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"’m","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":50,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" considering","item_id":"rs_m01","obfuscation":"xxxx","output_index":0,"sequence_number":51,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" whether","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":52,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" to","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":53,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" use","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":54,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" many","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":55,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" immutable","item_id":"rs_m01","obfuscation":"xxxxxx","output_index":0,"sequence_number":56,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" or","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":57,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" one","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":58,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" mutable","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":59,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" lifetime","item_id":"rs_m01","obfuscation":"xxxxxxx","output_index":0,"sequence_number":60,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" hints","item_id":"rs_m01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":61,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":".","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":62,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" It","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":63,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" might","item_id":"rs_m01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":64,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" help","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":65,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" to","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":66,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" show","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":67,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" an","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":68,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" example","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":69,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" of","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":70,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" mutable","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":71,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" borrowing","item_id":"rs_m01","obfuscation":"xxxxxx","output_index":0,"sequence_number":72,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" within","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":73,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" a","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":74,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" function","item_id":"rs_m01","obfuscation":"xxxxxxx","output_index":0,"sequence_number":75,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":".","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":76,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" Let","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":77,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"’s","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":78,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" put","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":79,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" this","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":80,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" all","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":81,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" together","item_id":"rs_m01","obfuscation":"xxxxxxx","output_index":0,"sequence_number":82,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" in","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":83,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" a","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":84,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" structured","item_id":"rs_m01","obfuscation":"xxxxx","output_index":0,"sequence_number":85,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" way","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":86,"summary_index":0}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"!","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":87,"summary_index":0}

event: response.reasoning_summary_text.done
data: {"type":"response.reasoning_summary_text.done","item_id":"rs_m01","output_index":0,"sequence_number":88,"summary_index":0,"text":"**Drafting text with format**\n\nI’m focusing on writing around 400 words, aiming for clarity with bullet points and a table in markdown. I need to ensure I clearly outline key points and rules related to moves, ownership transfer, drop, and borrowing rules. I’m considering whether to use many immutable or one mutable lifetime hints. It might help to show an example of mutable borrowing within a function. Let’s put this all together in a structured way!"}

event: response.reasoning_summary_part.done
data: {"type":"response.reasoning_summary_part.done","item_id":"rs_m01","output_index":0,"part":{"type":"summary_text","text":"**Drafting text with format**\n\nI’m focusing on writing around 400 words, aiming for clarity with bullet points and a table in markdown. I need to ensure I clearly outline key points and rules related to moves, ownership transfer, drop, and borrowing rules. I’m considering whether to use many immutable or one mutable lifetime hints. It might help to show an example of mutable borrowing within a function. Let’s put this all together in a structured way!"},"sequence_number":89,"summary_index":0}

event: response.reasoning_summary_part.added
data: {"type":"response.reasoning_summary_part.added","item_id":"rs_m01","output_index":0,"part":{"type":"summary_text","text":""},"sequence_number":90,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"**Refining borrowing examples**\n\nI","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":91,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" want","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":92,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" to","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":93,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" present","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":94,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" two","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":95,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" code","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":96,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" blocks","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":97,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" to","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":98,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" illustrate","item_id":"rs_m01","obfuscation":"xxxxx","output_index":0,"sequence_number":99,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" Rust","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":100,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"'s","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":101,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" move","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":102,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" and","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":103,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" borrowing","item_id":"rs_m01","obfuscation":"xxxxxx","output_index":0,"sequence_number":104,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" concepts","item_id":"rs_m01","obfuscation":"xxxxxxx","output_index":0,"sequence_number":105,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" clearly","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":106,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":".","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":107,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" The","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":108,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" first","item_id":"rs_m01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":109,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" example","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":110,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" shows","item_id":"rs_m01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":111,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" moving","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":112,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" a","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":113,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" value","item_id":"rs_m01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":114,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":":","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":115,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n\n```","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":116,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"rust","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":117,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\nfn","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":118,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" main","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":119,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"()","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":120,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" {","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":121,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n    let","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":122,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" s","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":123,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"1","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":124,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" =","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":125,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" String","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":126,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"::","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":127,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"from","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":128,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"(\"","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":129,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"hello","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":130,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\");","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":131,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n    let","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":132,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" s","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":133,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"2","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":134,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" =","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":135,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" s","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":136,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"1","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":137,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":";","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":138,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" //","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":139,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" s","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":140,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"1","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":141,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" moved","item_id":"rs_m01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":142,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" to","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":143,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" s","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":144,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"2","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":145,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n    println","item_id":"rs_m01","obfuscation":"xxxx","output_index":0,"sequence_number":146,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"!(\"{}\",","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":147,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" s","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":148,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"2","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":149,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":");","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":150,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n}","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":151,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n``","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":152,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"`","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":153,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n\nThe","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":154,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" second","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":155,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" example","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":156,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" demonstrates","item_id":"rs_m01","obfuscation":"xxx","output_index":0,"sequence_number":157,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" borrowing","item_id":"rs_m01","obfuscation":"xxxxxx","output_index":0,"sequence_number":158,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":":","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":159,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n\n```","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":160,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"rust","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":161,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\nfn","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":162,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" main","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":163,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"()","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":164,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" {","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":165,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n    let","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":166,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" mut","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":167,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" s","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":168,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" =","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":169,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" String","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":170,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"::","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":171,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"from","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":172,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"(\"","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":173,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"hello","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":174,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\");","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":175,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n    let","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":176,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" r","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":177,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"1","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":178,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" =","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":179,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" &","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":180,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"s","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":181,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":";","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":182,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" //","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":183,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" immutable","item_id":"rs_m01","obfuscation":"xxxxxx","output_index":0,"sequence_number":184,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" borrow","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":185,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n    let","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":186,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" r","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":187,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"2","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":188,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" =","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":189,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" &","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":190,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"s","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":191,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":";","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":192,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" //","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":193,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" another","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":194,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" immutable","item_id":"rs_m01","obfuscation":"xxxxxx","output_index":0,"sequence_number":195,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" borrow","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":196,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n    println","item_id":"rs_m01","obfuscation":"xxxx","output_index":0,"sequence_number":197,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"!(\"","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":198,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"{}","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":199,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" {}\",","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":200,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" r","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":201,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"1","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":202,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":",","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":203,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" r","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":204,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"2","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":205,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":");","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":206,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n}","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":207,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n``","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":208,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"`","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":209,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n\nI'll","item_id":"rs_m01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":210,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" note","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":211,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" that","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":212,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" mixing","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":213,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" immutable","item_id":"rs_m01","obfuscation":"xxxxxx","output_index":0,"sequence_number":214,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" and","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":215,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" mutable","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":216,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" bor","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":217,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"rows","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":218,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" can","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":219,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" lead","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":220,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" to","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":221,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" errors","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":222,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":",","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":223,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" so","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":224,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" I","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":225,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" should","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":226,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" separate","item_id":"rs_m01","obfuscation":"xxxxxxx","output_index":0,"sequence_number":227,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" those","item_id":"rs_m01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":228,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" examples","item_id":"rs_m01","obfuscation":"xxxxxxx","output_index":0,"sequence_number":229,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" to","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":230,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" avoid","item_id":"rs_m01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":231,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" confusion","item_id":"rs_m01","obfuscation":"xxxxxx","output_index":0,"sequence_number":232,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" for","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":233,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" the","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":234,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" user","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":235,"summary_index":1}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":".","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":236,"summary_index":1}

event: response.reasoning_summary_text.done
data: {"type":"response.reasoning_summary_text.done","item_id":"rs_m01","output_index":0,"sequence_number":237,"summary_index":1,"text":"**Refining borrowing examples**\n\nI want to present two code blocks to illustrate Rust's move and borrowing concepts clearly. The first example shows moving a value:\n\n```rust\nfn main() {\n    let s1 = String::from(\"hello\");\n    let s2 = s1; // s1 moved to s2\n    println!(\"{}\", s2);\n}\n```\n\nThe second example demonstrates borrowing:\n\n```rust\nfn main() {\n    let mut s = String::from(\"hello\");\n    let r1 = &s; // immutable borrow\n    let r2 = &s; // another immutable borrow\n    println!(\"{} {}\", r1, r2);\n}\n```\n\nI'll note that mixing immutable and mutable borrows can lead to errors, so I should separate those examples to avoid confusion for the user."}

event: response.reasoning_summary_part.done
data: {"type":"response.reasoning_summary_part.done","item_id":"rs_m01","output_index":0,"part":{"type":"summary_text","text":"**Refining borrowing examples**\n\nI want to present two code blocks to illustrate Rust's move and borrowing concepts clearly. The first example shows moving a value:\n\n```rust\nfn main() {\n    let s1 = String::from(\"hello\");\n    let s2 = s1; // s1 moved to s2\n    println!(\"{}\", s2);\n}\n```\n\nThe second example demonstrates borrowing:\n\n```rust\nfn main() {\n    let mut s = String::from(\"hello\");\n    let r1 = &s; // immutable borrow\n    let r2 = &s; // another immutable borrow\n    println!(\"{} {}\", r1, r2);\n}\n```\n\nI'll note that mixing immutable and mutable borrows can lead to errors, so I should separate those examples to avoid confusion for the user."},"sequence_number":238,"summary_index":1}

event: response.reasoning_summary_part.added
data: {"type":"response.reasoning_summary_part.added","item_id":"rs_m01","output_index":0,"part":{"type":"summary_text","text":""},"sequence_number":239,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"**Creating code examples and table**\n\nThe","item_id":"rs_m01","obfuscation":"xxxxxxx","output_index":0,"sequence_number":240,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" user","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":241,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" wants","item_id":"rs_m01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":242,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" two","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":243,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" short","item_id":"rs_m01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":244,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" blocks","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":245,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" for","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":246,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" demonstrating","item_id":"rs_m01","obfuscation":"xx","output_index":0,"sequence_number":247,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" Rust","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":248,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" concepts","item_id":"rs_m01","obfuscation":"xxxxxxx","output_index":0,"sequence_number":249,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":":","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":250,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" one","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":251,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" for","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":252,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" moves","item_id":"rs_m01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":253,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" and","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":254,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" the","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":255,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" other","item_id":"rs_m01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":256,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" for","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":257,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" borrowing","item_id":"rs_m01","obfuscation":"xxxxxx","output_index":0,"sequence_number":258,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":".","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":259,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" I","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":260,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"’ll","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":261,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" keep","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":262,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" these","item_id":"rs_m01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":263,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" separate","item_id":"rs_m01","obfuscation":"xxxxxxx","output_index":0,"sequence_number":264,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" as","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":265,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" requested","item_id":"rs_m01","obfuscation":"xxxxxx","output_index":0,"sequence_number":266,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":".","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":267,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" \n\nFor","item_id":"rs_m01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":268,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" the","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":269,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" move","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":270,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" example","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":271,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":",","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":272,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" I","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":273,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"’ll","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":274,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" use","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":275,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":":","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":276,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n\n```","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":277,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"rust","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":278,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\nfn","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":279,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" main","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":280,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"()","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":281,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" {","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":282,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n    let","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":283,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" s","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":284,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"1","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":285,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" =","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":286,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" String","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":287,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"::","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":288,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"from","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":289,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"(\"","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":290,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"hello","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":291,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\");","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":292,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n    let","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":293,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" s","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":294,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"2","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":295,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" =","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":296,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" s","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":297,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"1","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":298,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":";","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":299,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" //","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":300,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" s","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":301,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"1","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":302,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" moved","item_id":"rs_m01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":303,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" to","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":304,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" s","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":305,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"2","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":306,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n    println","item_id":"rs_m01","obfuscation":"xxxx","output_index":0,"sequence_number":307,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"!(\"{}\",","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":308,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" s","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":309,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"2","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":310,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":");","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":311,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n}","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":312,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n``","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":313,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"`","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":314,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n\nFor","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":315,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" borrowing","item_id":"rs_m01","obfuscation":"xxxxxx","output_index":0,"sequence_number":316,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":",","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":317,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" I","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":318,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"’ll","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":319,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" show","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":320,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" both","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":321,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" immutable","item_id":"rs_m01","obfuscation":"xxxxxx","output_index":0,"sequence_number":322,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" and","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":323,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" mutable","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":324,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" bor","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":325,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"rows","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":326,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":":","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":327,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n\n```","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":328,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"rust","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":329,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\nfn","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":330,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" main","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":331,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"()","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":332,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" {","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":333,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n    let","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":334,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" mut","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":335,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" s","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":336,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" =","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":337,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" String","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":338,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"::","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":339,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"from","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":340,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"(\"","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":341,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"hello","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":342,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\");","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":343,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n    \n    {","item_id":"rs_m01","obfuscation":"xxxxx","output_index":0,"sequence_number":344,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n        let","item_id":"rs_m01","obfuscation":"xxxx","output_index":0,"sequence_number":345,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" r","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":346,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"1","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":347,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" =","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":348,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" &","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":349,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"s","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":350,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":";","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":351,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" //","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":352,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" immutable","item_id":"rs_m01","obfuscation":"xxxxxx","output_index":0,"sequence_number":353,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" borrow","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":354,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n        let","item_id":"rs_m01","obfuscation":"xxxx","output_index":0,"sequence_number":355,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" r","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":356,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"2","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":357,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" =","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":358,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" &","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":359,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"s","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":360,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":";","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":361,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" //","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":362,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" multiple","item_id":"rs_m01","obfuscation":"xxxxxxx","output_index":0,"sequence_number":363,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" immutable","item_id":"rs_m01","obfuscation":"xxxxxx","output_index":0,"sequence_number":364,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" bor","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":365,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"rows","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":366,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" allowed","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":367,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n        println","item_id":"rs_m01","obfuscation":"","output_index":0,"sequence_number":368,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"!(\"","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":369,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"{}","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":370,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" {}\",","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":371,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" r","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":372,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"1","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":373,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":",","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":374,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" r","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":375,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"2","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":376,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":");","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":377,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n    }","item_id":"rs_m01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":378,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n\n    {","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":379,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n        let","item_id":"rs_m01","obfuscation":"xxxx","output_index":0,"sequence_number":380,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" r","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":381,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"3","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":382,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" =","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":383,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" &","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":384,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"mut","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":385,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" s","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":386,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":";","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":387,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" //","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":388,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" mutable","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":389,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" borrow","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":390,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n        r","item_id":"rs_m01","obfuscation":"xxxxxx","output_index":0,"sequence_number":391,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"3","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":392,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":".push","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":393,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"_str","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":394,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"(\"","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":395,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" world","item_id":"rs_m01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":396,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\");","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":397,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n        println","item_id":"rs_m01","obfuscation":"","output_index":0,"sequence_number":398,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"!(\"{}\",","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":399,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" r","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":400,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"3","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":401,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":");","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":402,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n    }","item_id":"rs_m01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":403,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n}","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":404,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n``","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":405,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"`","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":406,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n\nAdditionally","item_id":"rs_m01","obfuscation":"xx","output_index":0,"sequence_number":407,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":",","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":408,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" I","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":409,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"’ll","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":410,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" include","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":411,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" a","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":412,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" markdown","item_id":"rs_m01","obfuscation":"xxxxxxx","output_index":0,"sequence_number":413,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" table","item_id":"rs_m01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":414,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" to","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":415,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" summarize","item_id":"rs_m01","obfuscation":"xxxxxx","output_index":0,"sequence_number":416,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" the","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":417,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" concepts","item_id":"rs_m01","obfuscation":"xxxxxxx","output_index":0,"sequence_number":418,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":":","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":419,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n\n|","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":420,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" Concept","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":421,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"                |","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":422,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" Description","item_id":"rs_m01","obfuscation":"xxxx","output_index":0,"sequence_number":423,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"                |","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":424,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n|","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":425,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"----------------","item_id":"rs_m01","obfuscation":"","output_index":0,"sequence_number":426,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"-------","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":427,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"|","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":428,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"----------------","item_id":"rs_m01","obfuscation":"","output_index":0,"sequence_number":429,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"------------","item_id":"rs_m01","obfuscation":"xxxx","output_index":0,"sequence_number":430,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"|","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxxx","output_index":0,"sequence_number":431,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n|","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":432,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" Ownership","item_id":"rs_m01","obfuscation":"xxxxxx","output_index":0,"sequence_number":433,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"             |","item_id":"rs_m01","obfuscation":"xx","output_index":0,"sequence_number":434,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" The","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":435,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" owner","item_id":"rs_m01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":436,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" of","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":437,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" a","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":438,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" value","item_id":"rs_m01","obfuscation":"xxxxxxxxxx","output_index":0,"sequence_number":439,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"      |","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":440,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n|","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":441,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" Move","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":442,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"                  |","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":443,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" Transfers","item_id":"rs_m01","obfuscation":"xxxxxx","output_index":0,"sequence_number":444,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" ownership","item_id":"rs_m01","obfuscation":"xxxxxx","output_index":0,"sequence_number":445,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"        |","item_id":"rs_m01","obfuscation":"xxxxxxx","output_index":0,"sequence_number":446,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n|","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":447,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" Borrow","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":448,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"ing","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":449,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"             |","item_id":"rs_m01","obfuscation":"xx","output_index":0,"sequence_number":450,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" Temporary","item_id":"rs_m01","obfuscation":"xxxxxx","output_index":0,"sequence_number":451,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" references","item_id":"rs_m01","obfuscation":"xxxxx","output_index":0,"sequence_number":452,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"        |","item_id":"rs_m01","obfuscation":"xxxxxxx","output_index":0,"sequence_number":453,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"\n|","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":454,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" Mutable","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":455,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" borrow","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":456,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" rule","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":457,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":"    |","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":458,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" Only","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":459,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" one","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxx","output_index":0,"sequence_number":460,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" mutable","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":461,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" borrow","item_id":"rs_m01","obfuscation":"xxxxxxxxx","output_index":0,"sequence_number":462,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" allowed","item_id":"rs_m01","obfuscation":"xxxxxxxx","output_index":0,"sequence_number":463,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" at","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxx","output_index":0,"sequence_number":464,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" a","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":465,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" time","item_id":"rs_m01","obfuscation":"xxxxxxxxxxx","output_index":0,"sequence_number":466,"summary_index":2}

event: response.reasoning_summary_text.delta
data: {"type":"response.reasoning_summary_text.delta","delta":" |","item_id":"rs_m01","obfuscation":"xxxxxxxxxxxxxx","output_index":0,"sequence_number":467,"summary_index":2}

event: response.reasoning_summary_text.done
data: {"type":"response.reasoning_summary_text.done","item_id":"rs_m01","output_index":0,"sequence_number":468,"summary_index":2,"text":"**Creating code examples and table**\n\nThe user wants two short blocks for demonstrating Rust concepts: one for moves and the other for borrowing. I’ll keep these separate as requested. \n\nFor the move example, I’ll use:\n\n```rust\nfn main() {\n    let s1 = String::from(\"hello\");\n    let s2 = s1; // s1 moved to s2\n    println!(\"{}\", s2);\n}\n```\n\nFor borrowing, I’ll show both immutable and mutable borrows:\n\n```rust\nfn main() {\n    let mut s = String::from(\"hello\");\n    \n    {\n        let r1 = &s; // immutable borrow\n        let r2 = &s; // multiple immutable borrows allowed\n        println!(\"{} {}\", r1, r2);\n    }\n\n    {\n        let r3 = &mut s; // mutable borrow\n        r3.push_str(\" world\");\n        println!(\"{}\", r3);\n    }\n}\n```\n\nAdditionally, I’ll include a markdown table to summarize the concepts:\n\n| Concept                | Description                |\n|-----------------------|----------------------------|\n| Ownership             | The owner of a value      |\n| Move                  | Transfers ownership        |\n| Borrowing             | Temporary references        |\n| Mutable borrow rule    | Only one mutable borrow allowed at a time |"}

event: response.reasoning_summary_part.done
data: {"type":"response.reasoning_summary_part.done","item_id":"rs_m01","output_index":0,"part":{"type":"summary_text","text":"**Creating code examples and table**\n\nThe user wants two short blocks for demonstrating Rust concepts: one for moves and the other for borrowing. I’ll keep these separate as requested. \n\nFor the move example, I’ll use:\n\n```rust\nfn main() {\n    let s1 = String::from(\"hello\");\n    let s2 = s1; // s1 moved to s2\n    println!(\"{}\", s2);\n}\n```\n\nFor borrowing, I’ll show both immutable and mutable borrows:\n\n```rust\nfn main() {\n    let mut s = String::from(\"hello\");\n    \n    {\n        let r1 = &s; // immutable borrow\n        let r2 = &s; // multiple immutable borrows allowed\n        println!(\"{} {}\", r1, r2);\n    }\n\n    {\n        let r3 = &mut s; // mutable borrow\n        r3.push_str(\" world\");\n        println!(\"{}\", r3);\n    }\n}\n```\n\nAdditionally, I’ll include a markdown table to summarize the concepts:\n\n| Concept                | Description                |\n|-----------------------|----------------------------|\n| Ownership             | The owner of a value      |\n| Move                  | Transfers ownership        |\n| Borrowing             | Temporary references        |\n| Mutable borrow rule    | Only one mutable borrow allowed at a time |"},"sequence_number":469,"summary_index":2}

event: response.output_item.done
data: {"type":"response.output_item.done","item":{"id":"rs_m01","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_m02","summary":[{"type":"summary_text","text":"**Drafting text with format**\n\nI’m focusing on writing around 400 words, aiming for clarity with bullet points and a table in markdown. I need to ensure I clearly outline key points and rules related to moves, ownership transfer, drop, and borrowing rules. I’m considering whether to use many immutable or one mutable lifetime hints. It might help to show an example of mutable borrowing within a function. Let’s put this all together in a structured way!"},{"type":"summary_text","text":"**Refining borrowing examples**\n\nI want to present two code blocks to illustrate Rust's move and borrowing concepts clearly. The first example shows moving a value:\n\n```rust\nfn main() {\n    let s1 = String::from(\"hello\");\n    let s2 = s1; // s1 moved to s2\n    println!(\"{}\", s2);\n}\n```\n\nThe second example demonstrates borrowing:\n\n```rust\nfn main() {\n    let mut s = String::from(\"hello\");\n    let r1 = &s; // immutable borrow\n    let r2 = &s; // another immutable borrow\n    println!(\"{} {}\", r1, r2);\n}\n```\n\nI'll note that mixing immutable and mutable borrows can lead to errors, so I should separate those examples to avoid confusion for the user."},{"type":"summary_text","text":"**Creating code examples and table**\n\nThe user wants two short blocks for demonstrating Rust concepts: one for moves and the other for borrowing. I’ll keep these separate as requested. \n\nFor the move example, I’ll use:\n\n```rust\nfn main() {\n    let s1 = String::from(\"hello\");\n    let s2 = s1; // s1 moved to s2\n    println!(\"{}\", s2);\n}\n```\n\nFor borrowing, I’ll show both immutable and mutable borrows:\n\n```rust\nfn main() {\n    let mut s = String::from(\"hello\");\n    \n    {\n        let r1 = &s; // immutable borrow\n        let r2 = &s; // multiple immutable borrows allowed\n        println!(\"{} {}\", r1, r2);\n    }\n\n    {\n        let r3 = &mut s; // mutable borrow\n        r3.push_str(\" world\");\n        println!(\"{}\", r3);\n    }\n}\n```\n\nAdditionally, I’ll include a markdown table to summarize the concepts:\n\n| Concept                | Description                |\n|-----------------------|----------------------------|\n| Ownership             | The owner of a value      |\n| Move                  | Transfers ownership        |\n| Borrowing             | Temporary references        |\n| Mutable borrow rule    | Only one mutable borrow allowed at a time |"}]},"output_index":0,"sequence_number":470}

event: response.output_item.added
data: {"type":"response.output_item.added","item":{"id":"msg_m01","type":"message","status":"in_progress","content":[],"role":"assistant"},"output_index":1,"sequence_number":471}

event: response.content_part.added
data: {"type":"response.content_part.added","content_index":0,"item_id":"msg_m01","output_index":1,"part":{"type":"output_text","annotations":[],"logprobs":[],"text":""},"sequence_number":472}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"##","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":473}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" W","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":474}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"prowad","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxx","output_index":1,"sequence_number":475}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"zenie","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxxx","output_index":1,"sequence_number":476}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"\n","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":477}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"Rust","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxxxx","output_index":1,"sequence_number":478}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" w","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":479}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"prowad","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxx","output_index":1,"sequence_number":480}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"za","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":481}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" system","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxx","output_index":1,"sequence_number":482}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" ownership","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxx","output_index":1,"sequence_number":483}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" i","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":484}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" borrowing","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxx","output_index":1,"sequence_number":485}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":",","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":486}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" by","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":487}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" zapew","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxx","output_index":1,"sequence_number":488}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"nić bezpieczeń","item_id":"msg_m01","logprobs":[],"obfuscation":"xx","output_index":1,"sequence_number":489}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"stwo pamię","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxx","output_index":1,"sequence_number":490}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"ci bez","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxx","output_index":1,"sequence_number":491}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" garbage collect","item_id":"msg_m01","logprobs":[],"obfuscation":"","output_index":1,"sequence_number":492}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"ora.","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxxxx","output_index":1,"sequence_number":493}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" Zami","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxxx","output_index":1,"sequence_number":494}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"ast ś","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxxx","output_index":1,"sequence_number":495}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"ledzić refer","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxx","output_index":1,"sequence_number":496}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"encje w","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxx","output_index":1,"sequence_number":497}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" czasie wykonywania","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":498}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":", kompil","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxx","output_index":1,"sequence_number":499}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"ator (borrow","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxx","output_index":1,"sequence_number":500}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" checker) spraw","item_id":"msg_m01","logprobs":[],"obfuscation":"x","output_index":1,"sequence_number":501}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"dza regu","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxx","output_index":1,"sequence_number":502}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"ły w czasie kom","item_id":"msg_m01","logprobs":[],"obfuscation":"x","output_index":1,"sequence_number":503}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"pilacji.\n\n##","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxx","output_index":1,"sequence_number":504}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" Ownership — podstawy\n","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxx","output_index":1,"sequence_number":505}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"- Każda warto","item_id":"msg_m01","logprobs":[],"obfuscation":"xxx","output_index":1,"sequence_number":506}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"ść w Rust ma jed","item_id":"msg_m01","logprobs":[],"obfuscation":"","output_index":1,"sequence_number":507}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"nego właściciela (","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":508}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"owner).\n-","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxx","output_index":1,"sequence_number":509}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" Kiedy owner wychodzi z","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxx","output_index":1,"sequence_number":510}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" zakresu, wartość jest zw","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxx","output_index":1,"sequence_number":511}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"al","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":512}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"niana (drop).\n- Pr","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":513}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"zeniesienie własności (move","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxx","output_index":1,"sequence_number":514}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":") powoduje, że poprzedni","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxx","output_index":1,"sequence_number":515}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" binding staje się nieużywalny","item_id":"msg_m01","logprobs":[],"obfuscation":"xx","output_index":1,"sequence_number":516}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" dla typów nie-kopi","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":517}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"owalnych (np. String).\n\nPrzyk","item_id":"msg_m01","logprobs":[],"obfuscation":"xxx","output_index":1,"sequence_number":518}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"ład move:\n```rust","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":519}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"\nfn main() {\n    let s1 = String","item_id":"msg_m01","logprobs":[],"obfuscation":"","output_index":1,"sequence_number":520}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"::from(\"hello","item_id":"msg_m01","logprobs":[],"obfuscation":"xxx","output_index":1,"sequence_number":521}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"\");\n    let s2 = s1; // s1","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxx","output_index":1,"sequence_number":522}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" zostało pr","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxx","output_index":1,"sequence_number":523}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"zeniesione do s2\n    // println!(\"{}\", s1","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxx","output_index":1,"sequence_number":524}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"); //","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxxx","output_index":1,"sequence_number":525}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" błąd: użycie przeniesionej wartości\n   ","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxx","output_index":1,"sequence_number":526}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" println","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxx","output_index":1,"sequence_number":527}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"!(\"{}\", s2);\n}\n```\n\n## Borrowing — odwołania","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxx","output_index":1,"sequence_number":528}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" i reguły\n- Zamiast przenosić właśc","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":529}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"icielstwo, można pożyczyć wartość przez referencję (&).\n- Ist","item_id":"msg_m01","logprobs":[],"obfuscation":"xxx","output_index":1,"sequence_number":530}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"nieją dwa rodzaje borrowów:\n  - Niemutowalne (&T): wiele","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxx","output_index":1,"sequence_number":531}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" takich borrowów może istnieć równocześnie.\n  - Mutowalne (&mut T","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxxx","output_index":1,"sequence_number":532}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"): tylko jeden mutowalny borrow może istnieć w danym czasie i nie może występ","item_id":"msg_m01","logprobs":[],"obfuscation":"xxx","output_index":1,"sequence_number":533}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"ować jednocześnie z żadnym niemutowalnym.\n- Borrowy mają krótszy czas","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxxx","output_index":1,"sequence_number":534}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" życia niż owner — borrow checker sprawdza, że referencje nie żyją dłużej niż owner.\n\n","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxx","output_index":1,"sequence_number":535}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"Przykład poprawnego borrowowania (najpierw niemutowalne, potem mutowalne):\n```rust\n","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":536}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"fn main() {\n    let mut s = String::from(\"hello\");\n\n    {\n        let r1 = &s;\n       ","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxx","output_index":1,"sequence_number":537}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" let r2 = &s;\n        println!(\"{} {}\", r1, r2);\n    } // r1, r2 wychod","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxx","output_index":1,"sequence_number":538}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"zą z zakresu\n\n    {\n        let r3 = &mut s;\n        r3.push_str(\" world\");\n        println!(\"{}\", r3);\n","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxx","output_index":1,"sequence_number":539}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"    }\n}\n```\n\n## Szybkie reguły / checklist\n- Move = transfer własności. Po movcie stary binding nie może być","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxx","output_index":1,"sequence_number":540}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" użyty.\n- Clone() = sklonuj wartość, jeśli chcesz zachować oryginał.\n- Borrow (&) = pożycz bez przenos","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxx","output_index":1,"sequence_number":541}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"zenia własności.\n- Nie więcej niż jeden &mut w danym czasie.\n- Moż","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxxxxxx","output_index":1,"sequence_number":542}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"esz mieć wiele & jednocześnie, ale wtedy nie możesz mieć &mut","item_id":"msg_m01","logprobs":[],"obfuscation":"xxx","output_index":1,"sequence_number":543}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":".\n\n## Zestawienie (szybka tabela)\n\n| Kon","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxx","output_index":1,"sequence_number":544}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"cepcja       | Krótki opis |\n|-----------------|-------------","item_id":"msg_m01","logprobs":[],"obfuscation":"xxx","output_index":1,"sequence_number":545}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"|\n| Ownership       | Każda wartość ma jednego właścic","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxx","output_index":1,"sequence_number":546}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"iela; drop przy opuszczeniu zakresu |\n| Move            |","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxx","output_index":1,"sequence_number":547}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" Przeniesienie właściciela; oryginał staje","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxx","output_index":1,"sequence_number":548}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" się nieużywalny |\n| & (borrow)     ","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxxxx","output_index":1,"sequence_number":549}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" | Niemutowalny dostęp bez przenoszenia właśc","item_id":"msg_m01","logprobs":[],"obfuscation":"xxx","output_index":1,"sequence_number":550}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"iciela; wiele naraz |\n| &mut (borrow)  ","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxx","output_index":1,"sequence_number":551}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":" | Mutowalny dostęp; tylko jeden w danym czasie |\n\n","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxxxxxx","output_index":1,"sequence_number":552}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"Jeżeli opanujesz te reguły, Rust umożli","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxxxxx","output_index":1,"sequence_number":553}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"wi bezpieczne zarządzanie pamięcią i współbież","item_id":"msg_m01","logprobs":[],"obfuscation":"xx","output_index":1,"sequence_number":554}

event: response.output_text.delta
data: {"type":"response.output_text.delta","content_index":0,"delta":"nością bez klasycznego GC.","item_id":"msg_m01","logprobs":[],"obfuscation":"xxxxxx","output_index":1,"sequence_number":555}

event: response.output_text.done
data: {"type":"response.output_text.done","content_index":0,"item_id":"msg_m01","logprobs":[],"output_index":1,"sequence_number":556,"text":"## Wprowadzenie\nRust wprowadza system ownership i borrowing, by zapewnić bezpieczeństwo pamięci bez garbage collectora. Zamiast śledzić referencje w czasie wykonywania, kompilator (borrow checker) sprawdza reguły w czasie kompilacji.\n\n## Ownership — podstawy\n- Każda wartość w Rust ma jednego właściciela (owner).\n- Kiedy owner wychodzi z zakresu, wartość jest zwalniana (drop).\n- Przeniesienie własności (move) powoduje, że poprzedni binding staje się nieużywalny dla typów nie-kopiowalnych (np. String).\n\nPrzykład move:\n```rust\nfn main() {\n    let s1 = String::from(\"hello\");\n    let s2 = s1; // s1 zostało przeniesione do s2\n    // println!(\"{}\", s1); // błąd: użycie przeniesionej wartości\n    println!(\"{}\", s2);\n}\n```\n\n## Borrowing — odwołania i reguły\n- Zamiast przenosić właścicielstwo, można pożyczyć wartość przez referencję (&).\n- Istnieją dwa rodzaje borrowów:\n  - Niemutowalne (&T): wiele takich borrowów może istnieć równocześnie.\n  - Mutowalne (&mut T): tylko jeden mutowalny borrow może istnieć w danym czasie i nie może występować jednocześnie z żadnym niemutowalnym.\n- Borrowy mają krótszy czas życia niż owner — borrow checker sprawdza, że referencje nie żyją dłużej niż owner.\n\nPrzykład poprawnego borrowowania (najpierw niemutowalne, potem mutowalne):\n```rust\nfn main() {\n    let mut s = String::from(\"hello\");\n\n    {\n        let r1 = &s;\n        let r2 = &s;\n        println!(\"{} {}\", r1, r2);\n    } // r1, r2 wychodzą z zakresu\n\n    {\n        let r3 = &mut s;\n        r3.push_str(\" world\");\n        println!(\"{}\", r3);\n    }\n}\n```\n\n## Szybkie reguły / checklist\n- Move = transfer własności. Po movcie stary binding nie może być użyty.\n- Clone() = sklonuj wartość, jeśli chcesz zachować oryginał.\n- Borrow (&) = pożycz bez przenoszenia własności.\n- Nie więcej niż jeden &mut w danym czasie.\n- Możesz mieć wiele & jednocześnie, ale wtedy nie możesz mieć &mut.\n\n## Zestawienie (szybka tabela)\n\n| Koncepcja       | Krótki opis |\n|-----------------|-------------|\n| Ownership       | Każda wartość ma jednego właściciela; drop przy opuszczeniu zakresu |\n| Move            | Przeniesienie właściciela; oryginał staje się nieużywalny |\n| & (borrow)      | Niemutowalny dostęp bez przenoszenia właściciela; wiele naraz |\n| &mut (borrow)   | Mutowalny dostęp; tylko jeden w danym czasie |\n\nJeżeli opanujesz te reguły, Rust umożliwi bezpieczne zarządzanie pamięcią i współbieżnością bez klasycznego GC."}

event: response.content_part.done
data: {"type":"response.content_part.done","content_index":0,"item_id":"msg_m01","output_index":1,"part":{"type":"output_text","annotations":[],"logprobs":[],"text":"## Wprowadzenie\nRust wprowadza system ownership i borrowing, by zapewnić bezpieczeństwo pamięci bez garbage collectora. Zamiast śledzić referencje w czasie wykonywania, kompilator (borrow checker) sprawdza reguły w czasie kompilacji.\n\n## Ownership — podstawy\n- Każda wartość w Rust ma jednego właściciela (owner).\n- Kiedy owner wychodzi z zakresu, wartość jest zwalniana (drop).\n- Przeniesienie własności (move) powoduje, że poprzedni binding staje się nieużywalny dla typów nie-kopiowalnych (np. String).\n\nPrzykład move:\n```rust\nfn main() {\n    let s1 = String::from(\"hello\");\n    let s2 = s1; // s1 zostało przeniesione do s2\n    // println!(\"{}\", s1); // błąd: użycie przeniesionej wartości\n    println!(\"{}\", s2);\n}\n```\n\n## Borrowing — odwołania i reguły\n- Zamiast przenosić właścicielstwo, można pożyczyć wartość przez referencję (&).\n- Istnieją dwa rodzaje borrowów:\n  - Niemutowalne (&T): wiele takich borrowów może istnieć równocześnie.\n  - Mutowalne (&mut T): tylko jeden mutowalny borrow może istnieć w danym czasie i nie może występować jednocześnie z żadnym niemutowalnym.\n- Borrowy mają krótszy czas życia niż owner — borrow checker sprawdza, że referencje nie żyją dłużej niż owner.\n\nPrzykład poprawnego borrowowania (najpierw niemutowalne, potem mutowalne):\n```rust\nfn main() {\n    let mut s = String::from(\"hello\");\n\n    {\n        let r1 = &s;\n        let r2 = &s;\n        println!(\"{} {}\", r1, r2);\n    } // r1, r2 wychodzą z zakresu\n\n    {\n        let r3 = &mut s;\n        r3.push_str(\" world\");\n        println!(\"{}\", r3);\n    }\n}\n```\n\n## Szybkie reguły / checklist\n- Move = transfer własności. Po movcie stary binding nie może być użyty.\n- Clone() = sklonuj wartość, jeśli chcesz zachować oryginał.\n- Borrow (&) = pożycz bez przenoszenia własności.\n- Nie więcej niż jeden &mut w danym czasie.\n- Możesz mieć wiele & jednocześnie, ale wtedy nie możesz mieć &mut.\n\n## Zestawienie (szybka tabela)\n\n| Koncepcja       | Krótki opis |\n|-----------------|-------------|\n| Ownership       | Każda wartość ma jednego właściciela; drop przy opuszczeniu zakresu |\n| Move            | Przeniesienie właściciela; oryginał staje się nieużywalny |\n| & (borrow)      | Niemutowalny dostęp bez przenoszenia właściciela; wiele naraz |\n| &mut (borrow)   | Mutowalny dostęp; tylko jeden w danym czasie |\n\nJeżeli opanujesz te reguły, Rust umożliwi bezpieczne zarządzanie pamięcią i współbieżnością bez klasycznego GC."},"sequence_number":557}

event: response.output_item.done
data: {"type":"response.output_item.done","item":{"id":"msg_m01","type":"message","status":"completed","content":[{"type":"output_text","annotations":[],"logprobs":[],"text":"## Wprowadzenie\nRust wprowadza system ownership i borrowing, by zapewnić bezpieczeństwo pamięci bez garbage collectora. Zamiast śledzić referencje w czasie wykonywania, kompilator (borrow checker) sprawdza reguły w czasie kompilacji.\n\n## Ownership — podstawy\n- Każda wartość w Rust ma jednego właściciela (owner).\n- Kiedy owner wychodzi z zakresu, wartość jest zwalniana (drop).\n- Przeniesienie własności (move) powoduje, że poprzedni binding staje się nieużywalny dla typów nie-kopiowalnych (np. String).\n\nPrzykład move:\n```rust\nfn main() {\n    let s1 = String::from(\"hello\");\n    let s2 = s1; // s1 zostało przeniesione do s2\n    // println!(\"{}\", s1); // błąd: użycie przeniesionej wartości\n    println!(\"{}\", s2);\n}\n```\n\n## Borrowing — odwołania i reguły\n- Zamiast przenosić właścicielstwo, można pożyczyć wartość przez referencję (&).\n- Istnieją dwa rodzaje borrowów:\n  - Niemutowalne (&T): wiele takich borrowów może istnieć równocześnie.\n  - Mutowalne (&mut T): tylko jeden mutowalny borrow może istnieć w danym czasie i nie może występować jednocześnie z żadnym niemutowalnym.\n- Borrowy mają krótszy czas życia niż owner — borrow checker sprawdza, że referencje nie żyją dłużej niż owner.\n\nPrzykład poprawnego borrowowania (najpierw niemutowalne, potem mutowalne):\n```rust\nfn main() {\n    let mut s = String::from(\"hello\");\n\n    {\n        let r1 = &s;\n        let r2 = &s;\n        println!(\"{} {}\", r1, r2);\n    } // r1, r2 wychodzą z zakresu\n\n    {\n        let r3 = &mut s;\n        r3.push_str(\" world\");\n        println!(\"{}\", r3);\n    }\n}\n```\n\n## Szybkie reguły / checklist\n- Move = transfer własności. Po movcie stary binding nie może być użyty.\n- Clone() = sklonuj wartość, jeśli chcesz zachować oryginał.\n- Borrow (&) = pożycz bez przenoszenia własności.\n- Nie więcej niż jeden &mut w danym czasie.\n- Możesz mieć wiele & jednocześnie, ale wtedy nie możesz mieć &mut.\n\n## Zestawienie (szybka tabela)\n\n| Koncepcja       | Krótki opis |\n|-----------------|-------------|\n| Ownership       | Każda wartość ma jednego właściciela; drop przy opuszczeniu zakresu |\n| Move            | Przeniesienie właściciela; oryginał staje się nieużywalny |\n| & (borrow)      | Niemutowalny dostęp bez przenoszenia właściciela; wiele naraz |\n| &mut (borrow)   | Mutowalny dostęp; tylko jeden w danym czasie |\n\nJeżeli opanujesz te reguły, Rust umożliwi bezpieczne zarządzanie pamięcią i współbieżnością bez klasycznego GC."}],"role":"assistant"},"output_index":1,"sequence_number":558}

event: response.completed
data: {"type":"response.completed","response":{"id":"resp_m01","object":"response","created_at":1796062141,"status":"completed","access_programs":null,"background":false,"completed_at":1796062153,"content_filters":[{"blocked":false,"source_type":"prompt","content_filter_raw":[],"content_filter_results":{"hate":{"filtered":false,"severity":"safe"},"sexual":{"filtered":false,"severity":"safe"},"violence":{"filtered":false,"severity":"safe"},"self_harm":{"filtered":false,"severity":"safe"},"jailbreak":{"detected":false,"filtered":false}},"content_filter_offsets":{"start_offset":0,"end_offset":1314,"check_offset":0}},{"blocked":false,"source_type":"completion","content_filter_raw":[],"content_filter_results":{"protected_material_code":{"detected":false,"filtered":false},"protected_material_text":{"detected":false,"filtered":false},"hate":{"filtered":false,"severity":"safe"},"sexual":{"filtered":false,"severity":"safe"},"violence":{"filtered":false,"severity":"safe"},"self_harm":{"filtered":false,"severity":"safe"}},"content_filter_offsets":{"start_offset":0,"end_offset":5830,"check_offset":0}}],"error":null,"frequency_penalty":0.0,"incomplete_details":null,"instructions":null,"max_output_tokens":null,"max_tool_calls":null,"model":"gpt-5-mini","moderation":null,"output":[{"id":"rs_m01","type":"reasoning","content":[],"encrypted_content":"ENCRYPTED_REASONING_PLACEHOLDER_m03","summary":[{"type":"summary_text","text":"**Drafting text with format**\n\nI’m focusing on writing around 400 words, aiming for clarity with bullet points and a table in markdown. I need to ensure I clearly outline key points and rules related to moves, ownership transfer, drop, and borrowing rules. I’m considering whether to use many immutable or one mutable lifetime hints. It might help to show an example of mutable borrowing within a function. Let’s put this all together in a structured way!"},{"type":"summary_text","text":"**Refining borrowing examples**\n\nI want to present two code blocks to illustrate Rust's move and borrowing concepts clearly. The first example shows moving a value:\n\n```rust\nfn main() {\n    let s1 = String::from(\"hello\");\n    let s2 = s1; // s1 moved to s2\n    println!(\"{}\", s2);\n}\n```\n\nThe second example demonstrates borrowing:\n\n```rust\nfn main() {\n    let mut s = String::from(\"hello\");\n    let r1 = &s; // immutable borrow\n    let r2 = &s; // another immutable borrow\n    println!(\"{} {}\", r1, r2);\n}\n```\n\nI'll note that mixing immutable and mutable borrows can lead to errors, so I should separate those examples to avoid confusion for the user."},{"type":"summary_text","text":"**Creating code examples and table**\n\nThe user wants two short blocks for demonstrating Rust concepts: one for moves and the other for borrowing. I’ll keep these separate as requested. \n\nFor the move example, I’ll use:\n\n```rust\nfn main() {\n    let s1 = String::from(\"hello\");\n    let s2 = s1; // s1 moved to s2\n    println!(\"{}\", s2);\n}\n```\n\nFor borrowing, I’ll show both immutable and mutable borrows:\n\n```rust\nfn main() {\n    let mut s = String::from(\"hello\");\n    \n    {\n        let r1 = &s; // immutable borrow\n        let r2 = &s; // multiple immutable borrows allowed\n        println!(\"{} {}\", r1, r2);\n    }\n\n    {\n        let r3 = &mut s; // mutable borrow\n        r3.push_str(\" world\");\n        println!(\"{}\", r3);\n    }\n}\n```\n\nAdditionally, I’ll include a markdown table to summarize the concepts:\n\n| Concept                | Description                |\n|-----------------------|----------------------------|\n| Ownership             | The owner of a value      |\n| Move                  | Transfers ownership        |\n| Borrowing             | Temporary references        |\n| Mutable borrow rule    | Only one mutable borrow allowed at a time |"}]},{"id":"msg_m01","type":"message","status":"completed","content":[{"type":"output_text","annotations":[],"logprobs":[],"text":"## Wprowadzenie\nRust wprowadza system ownership i borrowing, by zapewnić bezpieczeństwo pamięci bez garbage collectora. Zamiast śledzić referencje w czasie wykonywania, kompilator (borrow checker) sprawdza reguły w czasie kompilacji.\n\n## Ownership — podstawy\n- Każda wartość w Rust ma jednego właściciela (owner).\n- Kiedy owner wychodzi z zakresu, wartość jest zwalniana (drop).\n- Przeniesienie własności (move) powoduje, że poprzedni binding staje się nieużywalny dla typów nie-kopiowalnych (np. String).\n\nPrzykład move:\n```rust\nfn main() {\n    let s1 = String::from(\"hello\");\n    let s2 = s1; // s1 zostało przeniesione do s2\n    // println!(\"{}\", s1); // błąd: użycie przeniesionej wartości\n    println!(\"{}\", s2);\n}\n```\n\n## Borrowing — odwołania i reguły\n- Zamiast przenosić właścicielstwo, można pożyczyć wartość przez referencję (&).\n- Istnieją dwa rodzaje borrowów:\n  - Niemutowalne (&T): wiele takich borrowów może istnieć równocześnie.\n  - Mutowalne (&mut T): tylko jeden mutowalny borrow może istnieć w danym czasie i nie może występować jednocześnie z żadnym niemutowalnym.\n- Borrowy mają krótszy czas życia niż owner — borrow checker sprawdza, że referencje nie żyją dłużej niż owner.\n\nPrzykład poprawnego borrowowania (najpierw niemutowalne, potem mutowalne):\n```rust\nfn main() {\n    let mut s = String::from(\"hello\");\n\n    {\n        let r1 = &s;\n        let r2 = &s;\n        println!(\"{} {}\", r1, r2);\n    } // r1, r2 wychodzą z zakresu\n\n    {\n        let r3 = &mut s;\n        r3.push_str(\" world\");\n        println!(\"{}\", r3);\n    }\n}\n```\n\n## Szybkie reguły / checklist\n- Move = transfer własności. Po movcie stary binding nie może być użyty.\n- Clone() = sklonuj wartość, jeśli chcesz zachować oryginał.\n- Borrow (&) = pożycz bez przenoszenia własności.\n- Nie więcej niż jeden &mut w danym czasie.\n- Możesz mieć wiele & jednocześnie, ale wtedy nie możesz mieć &mut.\n\n## Zestawienie (szybka tabela)\n\n| Koncepcja       | Krótki opis |\n|-----------------|-------------|\n| Ownership       | Każda wartość ma jednego właściciela; drop przy opuszczeniu zakresu |\n| Move            | Przeniesienie właściciela; oryginał staje się nieużywalny |\n| & (borrow)      | Niemutowalny dostęp bez przenoszenia właściciela; wiele naraz |\n| &mut (borrow)   | Mutowalny dostęp; tylko jeden w danym czasie |\n\nJeżeli opanujesz te reguły, Rust umożliwi bezpieczne zarządzanie pamięcią i współbieżnością bez klasycznego GC."}],"role":"assistant"}],"parallel_tool_calls":true,"presence_penalty":0.0,"previous_response_id":null,"prompt_cache_key":null,"prompt_cache_retention":"in_memory","reasoning":{"context":"current_turn","effort":"medium","mode":"standard","summary":"detailed"},"safety_identifier":null,"service_tier":"default","store":false,"temperature":1.0,"text":{"format":{"type":"text"},"verbosity":"medium"},"tool_choice":"auto","tool_usage":{"image_gen":{"input_tokens":0,"input_tokens_details":{"image_tokens":0,"text_tokens":0},"output_tokens":0,"output_tokens_details":{"image_tokens":0,"text_tokens":0},"total_tokens":0},"web_search":{"num_requests":0}},"tools":[],"top_logprobs":0,"top_p":1.0,"truncation":"disabled","usage":{"input_tokens":62,"input_tokens_details":{"cache_write_tokens":0,"cached_tokens":0},"output_tokens":1536,"output_tokens_details":{"reasoning_tokens":768},"total_tokens":1598},"user":null,"metadata":{}},"sequence_number":559}

```

## Transcript 14: invalid API key (HTTP 401)

Recorded on 2026-11-30: the request of transcript 1, sent with a key that isn't valid.

Notes:
- HTTP status **401**, before any stream, with `Content-Type: application/json`.
- Unlike the 404 and 400 bodies, this one is compact JSON (one line, no trailing newline).
- `error.code` is the **string** `"401"`, not a name like `DeploymentNotFound`. There is no `type` and no `param`.
- The headers have no `x-ms-region` and no `Server: istio-envoy`, which the 404 and 400 responses had. Probably the key is checked at the gateway, before the request reaches the region.

```json
{"error":{"code":"401","message":"Access denied due to invalid subscription key or wrong API endpoint. Make sure to provide a valid key for an active subscription and use a correct regional API endpoint for your resource."}}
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

- `response.failed` events from Azure, e.g. `rate_limit_exceeded` or `context_length_exceeded`. None were recorded. See the next section.

## Error event shapes (from Codex tests, not recorded)

We have no recorded `response.failed` events from Azure (HTTP errors before the stream are in transcripts 10, 11 and 14). The following `response.failed` payloads come from the unit tests of `openai/codex` (`codex-rs/codex-api/src/sse/responses.rs`), with ids replaced. Each is sent as `event: response.failed\ndata: <json>\n\n`.

The payloads in this section are copied from [`openai/codex`](https://github.com/openai/codex), Copyright 2025 OpenAI, licensed under the Apache License 2.0, and changed: the ids are replaced and the `response.incomplete` payload is abbreviated. The license and the notice are in [`docs/licenses/codex/`](licenses/codex/).

```json
{"type":"response.failed","sequence_number":3,"response":{"id":"resp_codex01","object":"response","created_at":1755041560,"status":"failed","background":false,"error":{"code":"rate_limit_exceeded","message":"Rate limit reached for gpt-5.1 in organization org-AAA on tokens per min (TPM): Limit 30000, Used 22999, Requested 12528. Please try again in 11.054s. Visit https://platform.openai.com/account/rate-limits to learn more."}, "usage":null,"user":null,"metadata":{}}}
{"type":"response.failed","sequence_number":3,"response":{"id":"resp_codex01","object":"response","created_at":1759510079,"status":"failed","background":false,"error":{"code":"context_length_exceeded","message":"Your input exceeds the context window of this model. Please adjust your input and try again."},"usage":null,"user":null,"metadata":{}}}
{"type":"response.failed","sequence_number":3,"response":{"id":"resp_codex02","object":"response","created_at":1759771626,"status":"failed","background":false,"error":{"code":"insufficient_quota","message":"You exceeded your current quota, please check your plan and billing details. For more information on this error, read the docs: https://platform.openai.com/docs/guides/error-codes/api-errors."},"incomplete_details":null}}
```

`response.incomplete` from Azure is recorded in transcripts 5 and 6. The Codex test shape, abbreviated: the reason is in `response.incomplete_details.reason`, e.g. `"max_output_tokens"` or `"content_filter"`.

```json
{"type":"response.incomplete","response":{"id":"resp_codex03","incomplete_details":{"reason":"max_output_tokens"},"output":[]}}
```
