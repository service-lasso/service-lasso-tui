//go:build ignore

// Test-only Unicode fact extraction; never compiled into the Rust product.
// Run manually to reproduce managed_terminal/printable.rs from unchanged Go
// reference Unicode tables. Product builds and runtime do not use Go.
package main

import (
	"fmt"
	"unicode"
)

func main() {
	fmt.Println("// Unicode " + unicode.Version + " printability facts, matched to the unchanged Go reference.\n// Generated once for checked-in Rust data; no Go dependency at build or runtime.\npub(super) fn printable(c: char) -> bool {\n    let c = c as u32;\n    if (0x20..=0x7e).contains(&c) || c == 0x200d { return true; }\n    RANGES.binary_search_by(|&(lo,hi)| if c < lo { std::cmp::Ordering::Greater } else if c > hi { std::cmp::Ordering::Less } else { std::cmp::Ordering::Equal }).is_ok()\n}\nconst RANGES: &[(u32,u32)] = &[")
	start := -1
	for r := rune(0); r <= unicode.MaxRune+1; r++ {
		ok := r <= unicode.MaxRune && unicode.IsPrint(r)
		if ok && start < 0 {
			start = int(r)
		}
		if !ok && start >= 0 {
			fmt.Printf("    (0x%x,0x%x),\n", start, r-1)
			start = -1
		}
	}
	fmt.Println("]; ")
}
