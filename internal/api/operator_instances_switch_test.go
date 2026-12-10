package api

import (
	"errors"
	"reflect"
	"strings"
	"testing"
)

func instanceSwitchManager(t *testing.T, reads map[string]int) *ConnectionManager {
	t.Helper()
	manager, _, err := ResolveOperatorConnections(ConnectionOptions{
		ConfigPath: operatorReaderConfig(t, map[string]ConnectionProfile{
			"reader": {URL: "http://127.0.0.1:19001", TokenEnv: "READER_TOKEN"},
			"other":  {URL: "http://127.0.0.1:19002", TokenEnv: "OTHER_TOKEN"},
		}),
		Env: func(name string) string {
			reads[name]++
			switch name {
			case "READER_TOKEN":
				return "reader-token"
			case "OTHER_TOKEN":
				return "other-token"
			}
			return ""
		},
	})
	if err != nil {
		t.Fatal(err)
	}
	return manager
}

func TestConnectionManagerSwitchInstanceUsesMatchingConfiguredProfile(t *testing.T) {
	reads := map[string]int{}
	manager := instanceSwitchManager(t, reads)
	if manager.Current() != "reader" {
		t.Fatalf("unexpected initial profile %q", manager.Current())
	}
	clear(reads)
	client, err := manager.SwitchInstance("HTTP://127.0.0.1:19002/")
	if err != nil || client == nil {
		t.Fatalf("configured instance switch failed: %v", err)
	}
	if manager.Current() != "other" {
		t.Fatalf("switch selected %q instead of the matching profile", manager.Current())
	}
	if client.operatorToken != "other-token" {
		t.Fatal("switch did not use the matching profile's own credential")
	}
	if reads["OTHER_TOKEN"] != 1 || reads["READER_TOKEN"] != 0 {
		t.Fatalf("switch read the wrong credential reference: %v", reads)
	}
	if len(manager.Names()) != 2 {
		t.Fatal("switch created or removed a profile instead of using the configured one")
	}
}

func TestConnectionManagerSwitchInstanceRefusesUnconfiguredInstance(t *testing.T) {
	reads := map[string]int{}
	manager := instanceSwitchManager(t, reads)
	beforeCurrent := manager.Current()
	beforeProfile := manager.CurrentProfile()
	beforeNames := manager.Names()
	clear(reads)
	_, err := manager.SwitchInstance("http://127.0.0.1:19003")
	var configured *ConfigurationError
	if !errors.As(err, &configured) || configured.Kind != ConfigurationErrorInstanceProfileNotFound {
		t.Fatalf("unconfigured instance was not refused with a typed error: %v", err)
	}
	if configured.Error() != "no configured connection profile for this instance (add one to the connections file)" {
		t.Fatalf("unexpected refusal reason %q", configured.Error())
	}
	if manager.Current() != beforeCurrent || !reflect.DeepEqual(manager.CurrentProfile(), beforeProfile) ||
		!reflect.DeepEqual(manager.Names(), beforeNames) {
		t.Fatal("refused switch changed the current client profile")
	}
	if len(reads) != 0 {
		t.Fatalf("refused switch read a credential reference: %v", reads)
	}
	var invalid *ConfigurationError
	if _, err := manager.SwitchInstance("http://192.0.2.4:19002"); !errors.As(err, &invalid) ||
		invalid.Kind != ConfigurationErrorInvalidURL || manager.Current() != beforeCurrent {
		t.Fatal("instance switch admitted or changed state for a non-loopback target")
	}
}

func TestConnectionManagerSwitchInstanceNeverForwardsCurrentCredential(t *testing.T) {
	reads := map[string]int{}
	manager := instanceSwitchManager(t, reads)
	clear(reads)
	if _, err := manager.SwitchInstance("http://127.0.0.1:19003"); err == nil {
		t.Fatal("unconfigured instance switch succeeded")
	}
	if len(reads) != 0 {
		t.Fatalf("unconfigured switch read the current credential: %v", reads)
	}
	for name, profile := range manager.profiles {
		if strings.Contains(profile.URL, "19003") {
			t.Fatalf("profile %q was attached to the unconfigured instance URL", name)
		}
		if profile.TokenEnv == "READER_TOKEN" && profile.URL != "http://127.0.0.1:19001" {
			t.Fatalf("current credential reference forwarded to another URL in profile %q", name)
		}
	}
	current := manager.CurrentProfile()
	if current.URL != "http://127.0.0.1:19001" || current.TokenEnv != "READER_TOKEN" {
		t.Fatal("current profile credential or URL changed after refusal")
	}
	client, err := manager.Client(manager.Current())
	if err != nil || client.operatorToken != "reader-token" {
		t.Fatal("current client credential changed after refusal")
	}
}
