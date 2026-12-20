package ui

// Breakpoint returns a stable layout tier, including the minimum viewport.
func Breakpoint(width, height int) int {
	if width < 80 || height < 24 {
		return 0
	}
	switch {
	case width >= 160:
		return 160
	case width >= 120:
		return 120
	case width >= 100:
		return 100
	}
	return 80
}
func Split(left, right []string, width int) []string {
	return SplitColumns(left, right, width, (width-1)/2)
}
func SplitColumns(left, right []string, width, leftWidth int) []string {
	if width < 120 {
		return append(append([]string{}, left...), right...)
	}
	a := max(1, min(leftWidth, width-2))
	b := width - a - 1
	out := []string{}
	for i := 0; i < max(len(left), len(right)); i++ {
		l, r := "", ""
		if i < len(left) {
			l = left[i]
		}
		if i < len(right) {
			r = right[i]
		}
		out = append(out, Fit(l, a)+" "+Fit(r, b))
	}
	return out
}
