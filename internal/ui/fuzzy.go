package ui

import (
	"unicode"
	"unicode/utf8"
)

// FuzzyMatchBounds returns complete nonoverlapping subsequence matches for
// next/previous navigation. FuzzySpans returns only the matched characters.
func FuzzyMatchBounds(text, query string) [][2]int {
	bounds, _ := fuzzyLogMatches(text, query)
	return bounds
}
func FuzzySpans(text, query string) [][2]int { _, spans := fuzzyLogMatches(text, query); return spans }
func FuzzyCount(text, query string) int {
	if query == "" {
		return 0
	}
	if logASCII(text) && logASCII(query) {
		next, count := 0, 0
		for i := 0; i < len(text); i++ {
			value, wanted := text[i], query[next]
			if value >= 'A' && value <= 'Z' {
				value += 'a' - 'A'
			}
			if wanted >= 'A' && wanted <= 'Z' {
				wanted += 'a' - 'A'
			}
			if value == wanted {
				next++
				if next == len(query) {
					count++
					next = 0
				}
			}
		}
		return count
	}
	wanted := []rune(query)
	next, count := 0, 0
	for _, r := range text {
		if unicode.ToLower(r) == unicode.ToLower(wanted[next]) {
			next++
			if next == len(wanted) {
				count++
				next = 0
			}
		}
	}
	return count
}
func fuzzyLogMatches(text, query string) ([][2]int, [][2]int) {
	wanted := []rune(query)
	if len(wanted) == 0 {
		return nil, nil
	}
	var bounds, spans [][2]int
	var candidate [][2]int
	next := 0
	for index, r := range text {
		if unicode.ToLower(r) != unicode.ToLower(wanted[next]) {
			continue
		}
		candidate = append(candidate, [2]int{index, index + utf8.RuneLen(r)})
		next++
		if next == len(wanted) {
			bounds = append(bounds, [2]int{candidate[0][0], candidate[len(candidate)-1][1]})
			firstSpan := len(spans)
			for _, span := range candidate {
				if len(spans) > firstSpan && spans[len(spans)-1][1] == span[0] {
					spans[len(spans)-1][1] = span[1]
				} else {
					spans = append(spans, span)
				}
			}
			candidate = candidate[:0]
			next = 0
		}
	}
	return bounds, spans
}
