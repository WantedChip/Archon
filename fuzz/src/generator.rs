//! Deterministic pseudo-random generation and mutation engines for Archon fuzz testing.

/// High-performance deterministic PRNG (Xoroshiro64** / SplitMix64 hybrid).
#[derive(Debug, Clone)]
pub struct FastRng {
    state: u64,
}

impl FastRng {
    /// Initializes a new PRNG with a seed.
    pub const fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { 0x517cc1b727220a95 } else { seed },
        }
    }

    /// Generates the next 64-bit pseudo-random unsigned integer.
    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }

    /// Generates a pseudo-random integer in the range `[0, max)`.
    #[inline]
    pub fn next_range(&mut self, max: usize) -> usize {
        if max == 0 {
            0
        } else {
            (self.next_u64() % (max as u64)) as usize
        }
    }

    /// Generates a floating point number in `[0.0, 1.0)`.
    #[inline]
    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    /// Generates a pseudo-random byte.
    #[inline]
    pub fn next_u8(&mut self) -> u8 {
        self.next_u64() as u8
    }

    /// Generates a pseudo-random boolean.
    #[inline]
    pub fn next_bool(&mut self) -> bool {
        (self.next_u64() & 1) == 1
    }

    /// Fills `buffer` with pseudo-random bytes.
    pub fn fill_bytes(&mut self, buffer: &mut [u8]) {
        for chunk in buffer.chunks_mut(8) {
            let val = self.next_u64();
            let bytes = val.to_le_bytes();
            let len = chunk.len();
            chunk.copy_from_slice(&bytes[..len]);
        }
    }
}

/// Mutates input byte slices using byte-level operations, injections, and token substitutions.
pub struct BufferMutator;

impl BufferMutator {
    /// Mutates an input buffer by flipping bits, swapping bytes, inserting dictionary tokens, or truncating.
    pub fn mutate(input: &[u8], rng: &mut FastRng, dict: &[&str]) -> Vec<u8> {
        if input.is_empty() {
            let len = rng.next_range(64) + 1;
            let mut buf = vec![0u8; len];
            rng.fill_bytes(&mut buf);
            return buf;
        }

        let mut buf = input.to_vec();
        let ops = rng.next_range(4) + 1;

        for _ in 0..ops {
            match rng.next_range(8) {
                0 => {
                    // Bit flip
                    let idx = rng.next_range(buf.len());
                    let bit = 1u8 << rng.next_range(8);
                    buf[idx] ^= bit;
                }
                1 => {
                    // Byte replacement
                    let idx = rng.next_range(buf.len());
                    buf[idx] = rng.next_u8();
                }
                2 => {
                    // Byte insertion
                    let idx = rng.next_range(buf.len() + 1);
                    buf.insert(idx, rng.next_u8());
                }
                3 => {
                    // Byte deletion
                    if buf.len() > 1 {
                        let idx = rng.next_range(buf.len());
                        buf.remove(idx);
                    }
                }
                4 => {
                    // Dictionary token insertion
                    if !dict.is_empty() {
                        let token = dict[rng.next_range(dict.len())];
                        let idx = rng.next_range(buf.len() + 1);
                        buf.splice(idx..idx, token.bytes());
                    }
                }
                5 => {
                    // Truncation
                    if buf.len() > 2 {
                        let new_len = rng.next_range(buf.len()) + 1;
                        buf.truncate(new_len);
                    }
                }
                6 => {
                    // Duplicate chunk
                    if buf.len() > 4 {
                        let start = rng.next_range(buf.len() - 2);
                        let len = rng.next_range(buf.len() - start).min(32);
                        let chunk = buf[start..start + len].to_vec();
                        let target = rng.next_range(buf.len());
                        buf.splice(target..target, chunk);
                    }
                }
                _ => {
                    // Inject multi-byte Unicode or control characters
                    let idx = rng.next_range(buf.len() + 1);
                    let special = [
                        "\0",
                        "\r\n",
                        "\u{FEFF}",
                        "\u{0000}",
                        "\u{1F525}",
                        "/*\0*/",
                        "//\r\n",
                        "[[[[",
                        "]]]]",
                        "{{{{",
                        "}}}}",
                    ];
                    let chosen = special[rng.next_range(special.len())];
                    buf.splice(idx..idx, chosen.bytes());
                }
            }
        }

        buf
    }
}

/// Generates structurally challenging or pathological syntax snippets for languages.
pub struct StructuralMutator;

impl StructuralMutator {
    /// Generates deeply nested bracket/brace hierarchy to stress parser call stacks.
    pub fn deeply_nested_brackets(depth: usize, open: &str, close: &str, inner: &str) -> String {
        let mut out = String::with_capacity((open.len() + close.len()) * depth + inner.len());
        for _ in 0..depth {
            out.push_str(open);
        }
        out.push_str(inner);
        for _ in 0..depth {
            out.push_str(close);
        }
        out
    }

    /// Generates a deeply nested JSON configuration object or array.
    pub fn deeply_nested_json(depth: usize) -> String {
        let mut out = String::with_capacity(depth * 16);
        for i in 0..depth {
            out.push_str(&format!("{{\"layer_{}\":", i));
        }
        out.push_str("{\"root\":\"deep\"}");
        for _ in 0..depth {
            out.push('}');
        }
        out
    }

    /// Generates pathological TypeScript syntax.
    pub fn pathological_typescript(rng: &mut FastRng) -> String {
        match rng.next_range(5) {
            0 => {
                // Deep nested type-only generics
                Self::deeply_nested_brackets(
                    rng.next_range(200) + 20,
                    "Promise<Array<Map<string, ",
                    ">>>",
                    "number",
                )
            }
            1 => {
                // Broken multi-barrel import/export statements
                let count = rng.next_range(50) + 5;
                let mut s = String::new();
                for i in 0..count {
                    s.push_str(&format!(
                        "import {{ a as b{}, type C{} }} from './barrel_{}';\n",
                        i, i, i
                    ));
                    s.push_str(&format!(
                        "export {{ b{} as out{} }} from './barrel_{}';\n",
                        i, i, i
                    ));
                }
                s
            }
            2 => {
                // Huge unclosed template literal with null characters and emojis
                let mut s = String::from("const template = `start\n");
                for _ in 0..rng.next_range(100) {
                    s.push_str("line ${call()} \0 \u{1F980} \\u0000 \r\n");
                }
                s
            }
            3 => {
                // Alternating class heritage cycles and decorator chains
                let mut s = String::new();
                for i in 0..rng.next_range(30) + 5 {
                    s.push_str(&format!(
                        "@Injectable(@Param('{}'))\nexport class Service{} extends Base{} {{\n",
                        i,
                        i,
                        i + 1
                    ));
                    s.push_str("  async exec() { await import('./mod'); }\n}\n");
                }
                s
            }
            _ => {
                // Malformed TSX JSX tags
                Self::deeply_nested_brackets(
                    rng.next_range(100) + 10,
                    "<Fragment><div className=\"wrap\">",
                    "</div></Fragment>",
                    "<span>content</span>",
                )
            }
        }
    }

    /// Generates pathological Python syntax.
    pub fn pathological_python(rng: &mut FastRng) -> String {
        match rng.next_range(5) {
            0 => {
                // Extreme indentation and nested with/try/for blocks
                let depth = rng.next_range(80) + 10;
                let mut s = String::new();
                for i in 0..depth {
                    s.push_str(&"    ".repeat(i));
                    s.push_str(&format!("with context_mgr_{}():\n", i));
                }
                s.push_str(&"    ".repeat(depth));
                s.push_str("from service.lazy import TargetClass\n");
                s
            }
            1 => {
                // Malformed __all__ export lists with non-string elements
                let mut s = String::from("__all__ = [");
                for i in 0..rng.next_range(50) + 5 {
                    if rng.next_bool() {
                        s.push_str(&format!("\"Exported_{}\", ", i));
                    } else {
                        s.push_str(&format!("123_{}, [None, ...], ", i));
                    }
                }
                s.push_str("]\n");
                s
            }
            2 => {
                // Deeply nested conditional imports (sys.version_info and TYPE_CHECKING)
                let mut s = String::new();
                for i in 0..rng.next_range(30) + 5 {
                    s.push_str(&format!("if sys.version_info >= (3, {}):\n    import pkg_{}\nelse:\n    import pkg_fallback_{}\n", i, i, i));
                }
                s
            }
            3 => {
                // Unclosed triple quotes with embedded null bytes
                "def test():\n    \"\"\"Docstring with null \0 and emoji 🚀 without closing delimiter\n    return 42\n".to_string()
            }
            _ => {
                // Long chain of decorators on async methods
                let mut s = String::new();
                for i in 0..rng.next_range(50) + 10 {
                    s.push_str(&format!("@decorator_{}(param={})\n", i, i));
                }
                s.push_str("async def decorated_handler():\n    pass\n");
                s
            }
        }
    }

    /// Generates pathological Go syntax.
    pub fn pathological_go(rng: &mut FastRng) -> String {
        match rng.next_range(4) {
            0 => {
                // Massive grouped import with blank, dot, and aliased imports
                let mut s = String::from("package main\n\nimport (\n");
                for i in 0..rng.next_range(50) + 10 {
                    match i % 3 {
                        0 => s.push_str(&format!("\t_ \"github.com/org/pkg_{}\"\n", i)),
                        1 => s.push_str(&format!("\t. \"github.com/org/dot_{}\"\n", i)),
                        _ => s.push_str(&format!("\talias{} \"github.com/org/named_{}\"\n", i, i)),
                    }
                }
                s.push_str(")\n");
                s
            }
            1 => {
                // Deeply nested struct & interface embeddings
                let mut s = String::from("package domain\n\n");
                for i in 0..rng.next_range(30) + 5 {
                    s.push_str(&format!(
                        "type Interface{} interface {{\n\tInterface{}\n\tExec() error\n}}\n",
                        i,
                        i + 1
                    ));
                }
                s
            }
            2 => {
                // Unclosed raw string literals with multi-byte runes
                "package broken\n\nconst Payload = `raw string without closure\nwith runes: 日本語, \0, 🦀\n".to_string()
            }
            _ => {
                // Function with deeply nested closure definitions
                let depth = rng.next_range(40) + 5;
                let mut s = String::from("package closure\n\nfunc Run() {\n");
                for _ in 0..depth {
                    s.push_str("go func() {\n");
                }
                s.push_str("println(\"innermost\")\n");
                for _ in 0..depth {
                    s.push_str("}()\n");
                }
                s.push_str("}\n");
                s
            }
        }
    }

    /// Generates pathological Rust syntax.
    pub fn pathological_rust(rng: &mut FastRng) -> String {
        match rng.next_range(4) {
            0 => {
                // Nested use-tree explosion
                let depth = rng.next_range(30) + 5;
                let mut s = String::from("pub use crate::");
                for i in 0..depth {
                    s.push_str(&format!("mod_{}::{{", i));
                }
                s.push_str("TargetSymbol");
                for _ in 0..depth {
                    s.push('}');
                }
                s.push_str(";\n");
                s
            }
            1 => {
                // Massive macro invocation with unclosed braces/brackets
                let mut s = String::from("macro_rules! bomb { () => { ");
                for _ in 0..rng.next_range(200) + 20 {
                    s.push_str("({[");
                }
                s.push_str("42");
                for _ in 0..rng.next_range(200) + 20 {
                    s.push_str("]})");
                }
                s.push_str("}; }\n");
                s
            }
            2 => {
                // Trait bounds with cyclic higher-ranked lifetimes
                let mut s = String::from(
                    "pub trait Complex<T> where T: for<'a> Fn(&'a str) -> &'a str {\n",
                );
                s.push_str("    type Assoc: std::fmt::Debug + Send + Sync;\n");
                s.push_str("    fn call(&self) -> Self::Assoc;\n}\n");
                s
            }
            _ => {
                // Raw string literal with hashes and null bytes
                "pub const RAW: &str = r####\"unclosed raw string with null: \0, emoji: 🚀 and hashes ### \"#;\n".to_string()
            }
        }
    }
}
