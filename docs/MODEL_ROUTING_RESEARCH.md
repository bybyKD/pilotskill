# Codex model routing research

Reviewed 31 December 2026. Model names, rates and plan rules can change. Check the active Codex model picker and OpenAI's current documentation before making a recommendation.

## Recommendation

Use the active model for short tasks when switching would add overhead. For a new substantial task, start with GPT-6.2 Sol at medium effort. Choose a different model when the task calls for it.

| Work | Suggested model and effort |
| --- | --- |
| Repetitive, bounded edits with clear checks | GPT-6 Luna, low or medium |
| Routine implementation, debugging and planning | GPT-6.2 Sol, medium |
| Screenshots, visual QA and computer interaction | GPT-6.1 Terra, medium |
| Complex architecture, ambiguous cross-service failures, high-risk review | GPT-6.3 Astra, medium or high |

These are starting recommendations. Check availability in the user's picker and honor explicit model and effort choices. Escalate when evidence shows a cheaper route cannot meet the acceptance criteria. Use independent review for high-risk work when warranted.

## Account and allowance

The [OpenAI shared limits guide](https://help.openai.com/en/articles/20001625-understanding-chatgpt-and-codex-shared-usage-limits) describes the following windows for accounts with shared usage. Plus is still rolling out shared usage. Individual model or feature limits can also apply.

| Plan or seat | Included limit windows |
| --- | --- |
| Plus | Five-hour and weekly |
| Pro 100, 200, 500 | Weekly |
| Business Standard | Five-hour and weekly |
| Business Premium | Weekly |
| Free and Go | Codex access is included with limits that vary by plan. Check the account's Usage screen. |
| Enterprise and Edu | Check workspace agreement, billing model and administrator controls. |

A reset of one window does not refill another. Ask the signed-in host for a fresh usage snapshot when that surface is available. Otherwise use Settings → Usage or Codex `/status`. Never infer an individual's remaining allowance from the subscription name. Do not store account identifiers or personal usage in project files. Different users and workspaces have separate access and limits.

When allowance is tight, first reduce unnecessary context, avoid needless delegation and narrow the task. If the needed model is unavailable or the relevant window is exhausted, explain the constraint and suggest waiting or a smaller verifiable scope. Avoid silently lowering the quality bar. Do not purchase credits or enable paid API access automatically.

## Credit rates

The [OpenAI rate card](https://help.openai.com/en/articles/12642688-chatgpt-rate-card-for-plus-pro-and-business) lists these Standard-speed credits per million tokens at review time.

| Model | Uncached input | Cached input | Output |
| --- | ---: | ---: | ---: |
| GPT-6 Luna | 2.5 | 0.25 | 12.5 |
| GPT-6.1 Terra | 25 | 1.25 | 125 |
| GPT-6.2 Sol | 50 | 2.5 | 250 |
| GPT-6.3 Astra | 200 | 10 | 1,000 |

Count uncached and cached input separately. Estimated credits equal the sum of each token count times its rate divided by one million. These are published credit rates, not a prediction of a subscription percentage or actual charge. Speed settings can change rates. Check the current card and workspace terms. API key billing is separate.

## Orchestrator research

- [Codex Model Routing](https://github.com/erfanbahmani/codex-model-routing-skill) keeps the lead responsible for acceptance and delegates bounded work selectively. Its authors report 11 matched pairs with 0.98% fewer total tokens and 50.05% lower modeled credits. The credit difference reflects model pricing. Forced delegation used more tokens and missed a supplemental correctness check. These small studies do not establish universal savings.
- [Codex Model Routing](https://github.com/peterjohannmedina/codex-model-routing) offers optional local execution, explicit eligibility checks and measured-result feedback. Its recommendations do not switch the running native model. Its optional runtime adds dependencies and provider configuration.
- [Codex Orchestration](https://github.com/Cjbuilds/Codex-Orchestration) separates planning, advice and execution roles. Independent review can help complex tasks, while extra agents add context transfer and coordination costs.

OpenAI's [model selection guide](https://developers.openai.com/api/docs/guides/model-selection) recommends Sol for most Codex tasks, Luna for bounded work, Terra for visual work and Astra for complex work. OpenAI's [multi-agent guide](https://developers.openai.com/api/docs/guides/responses-multi-agent) notes that additional agents can increase token use.

## PilotSkill scope

Keep model selection advisory. A future integration could accept a user-provided or host-provided timestamped snapshot of plan, applicable remaining windows and available models. It should report unknown values explicitly, reject stale snapshots for quota-sensitive decisions and avoid storing private account details by default. Record task quality, latency and per-model usage with consent before claiming savings.

A recommendation cannot change an already running Codex model. Use the supported model picker or an explicitly authorized worker configuration. Keep permissions and approval policy unchanged. Avoid spawning a worker for a task the lead can finish directly.
