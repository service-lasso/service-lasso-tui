package ui

type Entry struct{ Name, Value string }

func KV(entries []Entry, width int) []string {
	key := 0
	for _, e := range entries {
		key = max(key, len(e.Name))
	}
	key = min(key, max(1, width/3))
	out := []string{}
	for _, e := range entries {
		out = append(out, Fit(e.Name, key)+"  "+Fit(e.Value, max(0, width-key-2)))
	}
	return out
}
