package app

import "unicode"

// fuzzyPositions returns rune positions, so multibyte labels remain aligned.
// A subsequence match preserves source order rather than reordering live rows.
func fuzzyPositions(label, query string) ([]int, bool) {
	wanted := []rune(query)
	if len(wanted) == 0 {
		return nil, true
	}
	positions := make([]int, 0, len(wanted))
	next := 0
	for i, r := range []rune(label) {
		if unicode.ToLower(r) == unicode.ToLower(wanted[next]) {
			positions = append(positions, i)
			next++
			if next == len(wanted) {
				return positions, true
			}
		}
	}
	return nil, false
}
func fuzzyRows(rows []string, query string) []int {
	indices := make([]int, 0, len(rows))
	for i, row := range rows {
		if _, ok := fuzzyPositions(row, query); ok {
			indices = append(indices, i)
		}
	}
	return indices
}
func fuzzyHighlight(label, query string, decorate func(string) string) string {
	positions, matched := fuzzyPositions(label, query)
	if !matched || len(positions) == 0 {
		return label
	}
	selected := make(map[int]bool, len(positions))
	for _, i := range positions {
		selected[i] = true
	}
	result := ""
	for i, r := range []rune(label) {
		if selected[i] {
			result += decorate(string(r))
		} else {
			result += string(r)
		}
	}
	return result
}
