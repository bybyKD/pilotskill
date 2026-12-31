//! Conservative English action matching. Mentions alone do not nominate a workflow.
use super::words;

struct Rule {
    intent: &'static str,
    skills: &'static [&'static str],
    actions: &'static [&'static str],
    objects: &'static [&'static str],
}

const RULES: &[Rule] = &[
    Rule {
        intent: "simplicity review",
        skills: &["ponytail-review"],
        actions: &["review", "inspect", "check"],
        objects: &[
            "unnecessary complexity",
            "overengineering",
            "bloat",
            "simplicity",
        ],
    },
    Rule {
        intent: "Ponytail usage help",
        skills: &["ponytail-help"],
        actions: &["show", "display", "open"],
        objects: &["ponytail help", "ponytail usage"],
    },
    Rule {
        intent: "lean implementation",
        skills: &["ponytail"],
        actions: &["implement", "build", "write", "fix", "refactor", "simplify"],
        objects: &[
            "feature",
            "function",
            "code",
            "module",
            "bug",
            "implementation",
        ],
    },
    Rule {
        intent: "repository quality audit",
        skills: &["ponytail-audit"],
        actions: &["audit", "review", "inspect"],
        objects: &[
            "whole repo",
            "whole repository",
            "entire repo",
            "entire codebase",
            "codebase",
        ],
    },
    Rule {
        intent: "shortcut ledger",
        skills: &["ponytail-debt"],
        actions: &["list", "inspect", "report", "show", "audit"],
        objects: &["shortcuts", "deferred shortcuts", "ponytail debt"],
    },
    Rule {
        intent: "Ponytail benchmark results",
        skills: &["ponytail-gain"],
        actions: &["show", "report", "display"],
        objects: &["ponytail savings", "ponytail gain", "ponytail impact"],
    },
    Rule {
        intent: "code review",
        skills: &["code-review", "ponytail-review"],
        actions: &["review", "reviewing", "look over", "look through", "check"],
        objects: &[
            "code",
            "patch",
            "diff",
            "pr",
            "pull request",
            "changes",
            "change",
        ],
    },
    Rule {
        intent: "debugging",
        skills: &["diagnosing-bugs"],
        actions: &[
            "debug",
            "diagnose",
            "investigate",
            "trace",
            "find",
            "track down",
            "fix",
        ],
        objects: &[
            "bug",
            "bugs",
            "failure",
            "failures",
            "crash",
            "crashes",
            "error",
            "issue",
            "regression",
            "cause",
            "why",
            "causes",
        ],
    },
    Rule {
        intent: "test development",
        skills: &["tdd"],
        actions: &[
            "write",
            "add",
            "create",
            "build",
            "implement",
            "use",
            "follow",
        ],
        objects: &[
            "regression tests",
            "tests first",
            "test driven",
            "red green refactor",
            "red green refactoring",
            "tests that reproduce",
        ],
    },
    Rule {
        intent: "security review",
        skills: &["security-best-practices"],
        actions: &["review", "audit", "assess", "check", "inspect"],
        objects: &["security", "vulnerabilities", "security practices"],
    },
    Rule {
        intent: "threat modeling",
        skills: &["security-threat-model"],
        actions: &["create", "build", "write", "perform", "conduct"],
        objects: &["threat model", "threat modeling", "threat modelling"],
    },
    Rule {
        intent: "browser automation",
        skills: &["playwright"],
        actions: &["test", "automate", "verify", "debug", "run"],
        objects: &[
            "browser",
            "browser tests",
            "browser interaction",
            "e2e tests",
            "end to end tests",
        ],
    },
    Rule {
        intent: "PDF documents",
        skills: &["pdf"],
        actions: &[
            "create", "extract", "merge", "read", "inspect", "generate", "edit",
        ],
        objects: &["pdf", "pdfs", "pdf document", "pdf files"],
    },
    Rule {
        intent: "CLI development",
        skills: &["cli-creator"],
        actions: &["build", "create", "implement", "scaffold"],
        objects: &["cli tool", "command line tool", "composable cli"],
    },
    Rule {
        intent: "specification writing",
        skills: &["to-spec"],
        actions: &["write", "create", "draft", "produce"],
        objects: &["product spec", "specification", "prd"],
    },
    Rule {
        intent: "ticket breakdown",
        skills: &["to-tickets"],
        actions: &["create", "write", "break down", "split"],
        objects: &["tickets", "issues", "implementation tasks"],
    },
    Rule {
        intent: "copywriting",
        skills: &["copywriting"],
        actions: &[
            "write", "draft", "prepare", "polish", "rewrite", "refine", "edit",
        ],
        objects: &[
            "copy", "headline", "tagline", "taglines", "slogan", "slogans",
        ],
    },
    Rule {
        intent: "Obsidian notes",
        skills: &["obsidian-markdown"],
        actions: &[
            "edit", "update", "write", "organize", "fix", "create", "format",
        ],
        objects: &["obsidian", "obsidian vault", "obsidian notes"],
    },
    Rule {
        intent: "prototype",
        skills: &["prototype"],
        actions: &["explore", "sketch", "create", "build", "make"],
        objects: &["interaction", "mockup", "prototype", "prototyping"],
    },
    Rule {
        intent: "interface design",
        skills: &["codebase-design"],
        actions: &["design", "plan", "review"],
        objects: &[
            "module",
            "modules",
            "interface",
            "interfaces",
            "architecture",
        ],
    },
    Rule {
        intent: "domain modeling",
        skills: &["domain-modeling"],
        actions: &["clarify", "define", "model", "design", "map"],
        objects: &[
            "domain terms",
            "domain terminology",
            "domain model",
            "business terminology",
            "business rules",
            "invariants",
        ],
    },
    Rule {
        intent: "design refinement",
        skills: &["unslop"],
        actions: &["refine", "improve", "redesign", "make", "remove"],
        objects: &["design", "dashboard", "generic design"],
    },
    Rule {
        intent: "agent instructions",
        skills: &["writing-for-agents"],
        actions: &["write", "edit", "update", "create", "revise"],
        objects: &["agent instructions", "agents", "agents md"],
    },
];

fn phrase_at(tokens: &[String], index: usize, phrase: &str) -> bool {
    let mut cursor = index;
    for part in phrase.split_whitespace() {
        if tokens.get(cursor).map(String::as_str) != Some(part) {
            return false;
        }
        cursor += 1;
    }
    cursor > index
}

fn informational(tokens: &[String]) -> bool {
    let start = tokens
        .iter()
        .find(|word| !matches!(word.as_str(), "please" | "could" | "can" | "you" | "kindly"));
    start.is_some_and(|word| {
        matches!(
            word.as_str(),
            "what" | "how" | "why" | "explain" | "describe" | "define"
        )
    })
}

fn command_position(tokens: &[String], index: usize) -> bool {
    index == 0
        || matches!(
            tokens[index - 1].as_str(),
            "please" | "kindly" | "you" | "me" | "to" | "should" | "must" | "also"
        )
}

fn matches_rule(clause: &[String], rule: &Rule) -> bool {
    if rule.intent == "debugging"
        && (0..clause.len()).any(|i| {
            command_position(clause, i)
                && matches!(clause[i].as_str(), "debug" | "diagnose")
                && clause
                    .get(i + 1)
                    .is_none_or(|word| matches!(word.as_str(), "it" | "this"))
        })
    {
        return true;
    }
    // "Prototype" is also a noun. Recognize its command form only at
    // the start of a clause or after a polite lead-in.
    if rule.intent == "prototype"
        && (0..clause.len()).any(|i| {
            clause[i] == "prototype"
                && clause[..i]
                    .iter()
                    .all(|w| matches!(w.as_str(), "please" | "could" | "can" | "you" | "kindly"))
        })
    {
        return true;
    }
    (0..clause.len()).any(|i| {
        command_position(clause, i)
            && rule
                .actions
                .iter()
                .any(|action| phrase_at(clause, i, action))
            && (i + 1..(i + 9).min(clause.len())).any(|j| {
                rule.objects
                    .iter()
                    .any(|object| phrase_at(clause, j, object))
            })
    })
}

pub(super) struct Intents {
    explicit: std::collections::BTreeSet<String>,
    whole: String,
    matched: Vec<&'static Rule>,
}

impl Intents {
    pub(super) fn new(prompt: &str) -> Self {
        let normalized = prompt
            .to_lowercase()
            .replace("don't", "do not")
            .replace("don’t", "do not");
        // Recognize explicit source filenames as code during intent matching.
        // Preserve punctuation so sentence and negation boundaries still apply.
        let normalized = normalized
            .split_inclusive(char::is_whitespace)
            .map(|token| {
                let word = token.trim_end();
                let suffix = &token[word.len()..];
                let core = word.trim_end_matches(['.', ',', ':']);
                let punctuation = &word[core.len()..];
                let is_code = core.rsplit_once('.').is_some_and(|(stem, ext)| {
                    !stem.is_empty()
                        && matches!(
                            ext,
                            "rs" | "py"
                                | "js"
                                | "ts"
                                | "tsx"
                                | "jsx"
                                | "go"
                                | "java"
                                | "rb"
                                | "c"
                                | "cpp"
                                | "h"
                                | "cs"
                        )
                });
                if is_code {
                    format!("code{punctuation}{suffix}")
                } else {
                    token.to_owned()
                }
            })
            .collect::<String>();
        let mut sentences = Vec::new();
        let mut sentence = String::new();
        let mut chars = normalized.chars().peekable();
        while let Some(c) = chars.next() {
            if matches!(c, ';' | '!' | '?' | '\n')
                || (c == '.' && chars.peek().is_none_or(|next| next.is_whitespace()))
            {
                sentences.push(std::mem::take(&mut sentence));
            } else {
                sentence.push(c);
            }
        }
        sentences.push(sentence);
        let mut clauses = Vec::new();
        let mut explicit = std::collections::BTreeSet::new();
        for sentence in sentences {
            let tokens: Vec<_> = sentence.split_whitespace().collect();
            for raw in tokens.split(|token| {
                matches!(
                    token.trim_matches(|c: char| !c.is_alphanumeric()),
                    "and" | "but" | "then"
                )
            }) {
                let clause = words(&raw.join(" "));
                if clause.is_empty() || informational(&clause) {
                    continue;
                }
                // Preserve punctuation inside skill names for exact explicit requests.
                // Prefixes are bounded by the maximum accepted skill-name length.
                let mut preceding = Vec::new();
                for (index, token) in raw.iter().enumerate() {
                    if words(token).iter().any(|word| is_negation(word)) {
                        break;
                    }
                    if *token == "use" && command_position(&preceding, preceding.len()) {
                        let mut name = String::new();
                        for part in &raw[index + 1..] {
                            let trimmed = part.trim_end_matches([',', ':', ')', ']', '"']);
                            if !name.is_empty() {
                                name.push(' ');
                            }
                            name.push_str(trimmed);
                            if name.len() > 128 {
                                break;
                            }
                            explicit.insert(name.clone());
                            if trimmed.len() != part.len() {
                                break;
                            }
                        }
                    }
                    preceding.extend(words(token));
                }
                let end = clause
                    .iter()
                    .position(|word| is_negation(word))
                    .unwrap_or(clause.len());
                clauses.push(clause[..end].to_vec());
            }
        }
        let matched = RULES
            .iter()
            .filter(|rule| clauses.iter().any(|clause| matches_rule(clause, rule)))
            .collect();
        Self {
            explicit,
            whole: normalized
                .trim()
                .trim_end_matches(['.', '!', '?'])
                .trim()
                .to_owned(),
            matched,
        }
    }

    pub(super) fn requests_rtk(&self) -> bool {
        self.whole == "rtk" || self.explicit.contains("rtk")
    }

    pub(super) fn reasons(&self, name: &str) -> Vec<String> {
        let normalized = name.to_lowercase();
        if self.whole == normalized {
            return vec![format!("Explicitly requested {name}")];
        }
        let mut reasons = Vec::new();
        if self.explicit.contains(&normalized) {
            reasons.push(format!("Explicitly requested {name}"));
        }
        for rule in &self.matched {
            if rule.skills.contains(&name) {
                reasons.push(rule.intent.to_string());
            }
        }
        reasons
    }
}

fn is_negation(word: &str) -> bool {
    matches!(
        word,
        "not" | "never" | "avoid" | "without" | "no" | "skip" | "dont"
    )
}
