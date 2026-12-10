package api

import (
	"errors"
	"reflect"
	"testing"
)

func ambiguousInstanceManager(t *testing.T, reads map[string]int) *ConnectionManager {
	t.Helper()
	manager, _, err := ResolveOperatorConnections(ConnectionOptions{
		ConfigPath: operatorReaderConfig(t, map[string]ConnectionProfile{
			"reader": {URL: "http://127.0.0.1:19001", TokenEnv: "READER_TOKEN"},
			"admin":  {URL: "http://127.0.0.1:19002", TokenEnv: "ADMIN_TOKEN"},
			"viewer": {URL: "HTTP://127.0.0.1:19002/", TokenEnv: "VIEWER_TOKEN"},
		}),
		Env: func(name string) string {
			reads[name]++
			switch name {
			case "READER_TOKEN", "ADMIN_TOKEN", "VIEWER_TOKEN":
				return "token-for-" + name
			}
			return ""
		},
	})
	if err != nil {
		t.Fatal(err)
	}
	return manager
}

func TestConnectionManagerInstanceProfileMatchRefusesAmbiguousOrigin(t *testing.T) {
	reads := map[string]int{}
	manager := ambiguousInstanceManager(t, reads)
	initial := manager.Current()
	name, matches := manager.InstanceProfileMatch("http://127.0.0.1:19002")
	if name != "" {
		t.Fatalf("ambiguous origin resolved to %q (matches %v)", name, matches)
	}
	if !reflect.DeepEqual(matches, []string{"admin", "viewer"}) {
		t.Fatalf("unexpected ambiguous candidates %v", matches)
	}
	if manager.HasInstanceProfile("http://127.0.0.1:19002") {
		t.Fatal("ambiguous origin reported as selectable")
	}
	clear(reads)
	client, err := manager.SwitchInstance("http://127.0.0.1:19002")
	var configuration *ConfigurationError
	if client != nil || !errors.As(err, &configuration) || configuration.Kind != ConfigurationErrorInstanceProfileAmbiguous {
		t.Fatalf("ambiguous switch was not refused: %v", err)
	}
	if manager.Current() != initial || len(reads) != 0 {
		t.Fatalf("ambiguous refusal changed profile or read credentials: current %q reads %v", manager.Current(), reads)
	}
}

func TestConnectionManagerInstanceProfileMatchKeepsCurrentProfile(t *testing.T) {
	reads := map[string]int{}
	manager := ambiguousInstanceManager(t, reads)
	if _, err := manager.Switch("admin"); err != nil {
		t.Fatal(err)
	}
	if name, _ := manager.InstanceProfileMatch("http://127.0.0.1:19002/"); name != "admin" {
		t.Fatalf("current matching profile not preferred: %q", name)
	}
	if name, matches := manager.InstanceProfileMatch("http://127.0.0.1:19001"); name != "reader" || len(matches) != 1 {
		t.Fatalf("unique match not selected: %q %v", name, matches)
	}
}
