use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, bail, Context, Result};

use crate::cpp_subset;

const COMMAND_PREFIX: &str = "910cmds{";
const CODE_PREFIX: &str = "910codetoolscmds";
const COMMAND_SEPARATOR: &str = "[}@{]";

#[derive(Debug, Clone)]
pub struct ProcessedText {
    pub output: String,
    pub variables: HashMap<String, String>,
}

#[derive(Debug)]
pub struct CommandEngine {
    variables: HashMap<String, String>,
    random_state: u64,
}

impl Default for CommandEngine {
    fn default() -> Self {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        Self {
            variables: HashMap::new(),
            random_state: seed ^ 0x9E37_79B9_7F4A_7C15,
        }
    }
}

impl CommandEngine {
    pub fn process_text(&mut self, input: &str) -> Result<ProcessedText> {
        let mut text = input.to_string();
        self.process_code_blocks(&mut text)?;
        text = self.process_command_blocks(&text)?;

        Ok(ProcessedText {
            output: text,
            variables: self.variables.clone(),
        })
    }

    pub fn variable_snapshot(&self) -> HashMap<String, String> {
        self.variables.clone()
    }

    fn process_code_blocks(&mut self, text: &mut String) -> Result<()> {
        loop {
            let Some(prefix_pos) = text.find(CODE_PREFIX) else {
                break;
            };

            let after_prefix = prefix_pos + CODE_PREFIX.len();
            let remainder = &text[after_prefix..];
            let trimmed = remainder.trim_start();
            let whitespace_len = remainder.len() - trimmed.len();
            let block_id_end = trimmed
                .find(char::is_whitespace)
                .unwrap_or(trimmed.len());
            let block_id = trimmed[..block_id_end].trim();

            if block_id.is_empty() || !block_id.starts_with('€') {
                bail!("Dopo 910codetoolscmds serve un identificatore, per esempio €1");
            }

            let code_start = after_prefix + whitespace_len + block_id_end;
            let closing_prefix = format!("{} $", block_id);
            let closing_relative = text[code_start..]
                .find(&closing_prefix)
                .ok_or_else(|| anyhow!("Chiusura del blocco {} non trovata", block_id))?;
            let closing_start = code_start + closing_relative;
            let variable_start = closing_start + closing_prefix.len();
            let variable_end = text[variable_start..]
                .find(|c: char| c.is_whitespace() || c == '}' || c == '"')
                .map(|offset| variable_start + offset)
                .unwrap_or(text.len());
            let variable_name = text[variable_start..variable_end].trim();

            if variable_name.is_empty() {
                bail!("Dopo {} serve il nome della variabile di destinazione", block_id);
            }

            let raw_code = text[code_start..closing_start].trim();
            let substituted = substitute_acc_code_variables(raw_code, &self.variables)?;
            let result = cpp_subset::execute(&substituted, block_id)
                .with_context(|| format!("Errore nel blocco C++ {}", block_id))?;
            self.variables
                .insert(variable_name.to_string(), result.to_string());

            text.replace_range(prefix_pos..variable_end, "");
        }

        Ok(())
    }

    fn process_command_blocks(&mut self, input: &str) -> Result<String> {
        let mut working = input.to_string();
        let mut search_from = 0usize;

        loop {
            let Some(relative_start) = working[search_from..].find(COMMAND_PREFIX) else {
                break;
            };
            let start = search_from + relative_start;
            let content_start = start + COMMAND_PREFIX.len();
            let end = find_command_block_end(&working, content_start)
                .ok_or_else(|| anyhow!("Blocco 910cmds non chiuso con }}"))?;
            let content = working[content_start..end].to_string();
            let replacement = self.execute_command_sequence(&content)?;
            working.replace_range(start..=end, &replacement);
            search_from = start + replacement.len();
        }

        Ok(working)
    }

    fn execute_command_sequence(&mut self, content: &str) -> Result<String> {
        let mut output = String::new();
        for raw_command in content.split(COMMAND_SEPARATOR) {
            let command = raw_command.trim();
            if command.is_empty() {
                continue;
            }

            let command_result = self.execute_command(command)?;
            if let Some(value) = command_result {
                output.push_str(&value);
            }
        }
        Ok(output)
    }

    fn execute_command(&mut self, source: &str) -> Result<Option<String>> {
        let (head, args_source) = source
            .split_once('#')
            .ok_or_else(|| anyhow!("Comando senza #: {}", source))?;
        let head = head.trim();
        let args_source = args_source.trim();

        let (command_name, save_variable) = match head.split_once('$') {
            Some((name, variable)) => {
                let variable = variable.trim();
                if variable.is_empty() {
                    bail!("Nome variabile vuoto nel comando {}", source);
                }
                (name.trim(), Some(variable))
            }
            None => (head, None),
        };

        let value = match command_name {
            "random" => {
                let arguments = split_arguments(args_source)?;
                if arguments.is_empty() {
                    bail!("random richiede almeno un valore");
                }
                let index = self.random_index(arguments.len());
                self.resolve_value(&arguments[index])?
            }
            "text.long" => {
                let value = self.resolve_value(args_source)?;
                value.chars().count().to_string()
            }
            "decimal.tobin" => {
                let value = self.resolve_integer(args_source)?;
                if value < 0 {
                    format!("-{:b}", value.unsigned_abs())
                } else {
                    format!("{:b}", value as u64)
                }
            }
            "number.add" => {
                let arguments = split_arguments(args_source)?;
                if arguments.len() < 2 {
                    bail!("number.add richiede almeno due numeri");
                }
                let mut total = 0i64;
                for argument in arguments {
                    total = total.wrapping_add(self.resolve_integer(&argument)?);
                }
                total.to_string()
            }
            "number.random" => {
                let arguments = split_arguments(args_source)?;
                if arguments.len() != 2 {
                    bail!("number.random richiede minimo@massimo");
                }
                let minimum = self.resolve_integer(&arguments[0])?;
                let maximum = self.resolve_integer(&arguments[1])?;
                if minimum > maximum {
                    bail!("number.random: il minimo non può superare il massimo");
                }
                let span = (maximum as i128 - minimum as i128 + 1) as u128;
                let random = self.next_random_u64() as u128 % span;
                (minimum as i128 + random as i128).to_string()
            }
            other => bail!("Comando 910 non supportato: {}", other),
        };

        if let Some(variable) = save_variable {
            self.variables.insert(variable.to_string(), value);
            Ok(None)
        } else {
            Ok(Some(value))
        }
    }

    fn resolve_integer(&self, source: &str) -> Result<i64> {
        let value = self.resolve_value(source)?;
        value
            .trim()
            .parse::<i64>()
            .with_context(|| format!("{} non è un numero intero", value))
    }

    fn resolve_value(&self, source: &str) -> Result<String> {
        let trimmed = source.trim();
        if let Some(variable_name) = trimmed.strip_prefix("910$") {
            let variable_name = variable_name.trim();
            return self
                .variables
                .get(variable_name)
                .cloned()
                .ok_or_else(|| anyhow!("Variabile ACC non trovata: {}", variable_name));
        }

        unquote(trimmed)
    }

    fn next_random_u64(&mut self) -> u64 {
        self.random_state = self
            .random_state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.random_state
    }

    fn random_index(&mut self, length: usize) -> usize {
        (self.next_random_u64() as usize) % length
    }
}

fn find_command_block_end(text: &str, mut index: usize) -> Option<usize> {
    while index < text.len() {
        if text[index..].starts_with(COMMAND_SEPARATOR) {
            index += COMMAND_SEPARATOR.len();
            continue;
        }
        if text.as_bytes()[index] == b'}' {
            return Some(index);
        }
        index += text[index..].chars().next()?.len_utf8();
    }
    None
}

fn split_arguments(source: &str) -> Result<Vec<String>> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut escaped = false;

    for ch in source.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            current.push(ch);
            continue;
        }
        if ch == '"' {
            quoted = !quoted;
            current.push(ch);
            continue;
        }
        if ch == '@' && !quoted {
            args.push(current.trim().to_string());
            current.clear();
        } else {
            current.push(ch);
        }
    }

    if quoted {
        bail!("Virgolette non chiuse in: {}", source);
    }
    args.push(current.trim().to_string());
    Ok(args)
}

fn unquote(source: &str) -> Result<String> {
    if source.starts_with('"') {
        if !source.ends_with('"') || source.len() < 2 {
            bail!("Stringa non chiusa: {}", source);
        }
        let inner = &source[1..source.len() - 1];
        let mut result = String::new();
        let mut escaped = false;
        for ch in inner.chars() {
            if escaped {
                let resolved = match ch {
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    '"' => '"',
                    '\\' => '\\',
                    other => other,
                };
                result.push(resolved);
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else {
                result.push(ch);
            }
        }
        if escaped {
            result.push('\\');
        }
        Ok(result)
    } else {
        Ok(source.to_string())
    }
}

fn substitute_acc_code_variables(
    source: &str,
    variables: &HashMap<String, String>,
) -> Result<String> {
    const PREFIX: &str = ":acccode tool *$";
    let mut output = String::new();
    let mut remaining = source;

    while let Some(start) = remaining.find(PREFIX) {
        output.push_str(&remaining[..start]);
        let variable_start = start + PREFIX.len();
        let after_start = &remaining[variable_start..];
        let end = after_start
            .find(':')
            .ok_or_else(|| anyhow!("Variabile acccode non chiusa con :"))?;
        let variable_name = after_start[..end].trim();
        let value = variables
            .get(variable_name)
            .ok_or_else(|| anyhow!("Variabile ACC non trovata nel codice: {}", variable_name))?;
        output.push_str(value);
        remaining = &after_start[end + 1..];
    }
    output.push_str(remaining);
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_and_length_and_binary() {
        let mut engine = CommandEngine::default();
        let result = engine
            .process_text(
                r#"910cmds{random$ciaooo#"ciao"@"ciao come stai"[}@{]text.long$booo#910$ciaooo[}@{]decimal.tobin#910$booo}a comestai"#,
            )
            .unwrap();
        assert!(result.output == "100a comestai" || result.output == "1110a comestai");
    }

    #[test]
    fn number_add_and_random() {
        let mut engine = CommandEngine::default();
        let result = engine
            .process_text(
                r#"910cmds{number.add$total#40@2[}@{]number.random#910$total@910$total}"#,
            )
            .unwrap();
        assert_eq!(result.output, "42");
        assert_eq!(result.variables.get("total").unwrap(), "42");
    }
}
