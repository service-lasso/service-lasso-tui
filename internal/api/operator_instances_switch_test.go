package api

import (
	"testing"
)

func TestConnectionManagerSwitchInstanceKeepsSessionOnlyLoopbackTarget(t *testing.T) {
	manager, _, err := ResolveOperatorConnections(ConnectionOptions{
		APIURL: "http://127.0.0.1:19001", TokenEnv: "INSTANCE_SWITCH_TOKEN",
		Env: func(name string) string {
			if name == "INSTANCE_SWITCH_TOKEN" {
				return "synthetic-session-token"
			}
			return ""
		},
	})
	if err != nil {
		t.Fatal(err)
	}
	original := manager.Current()
	before := len(manager.Names())
	client, err := manager.SwitchInstance("http://127.0.0.1:19002")
	if err != nil || client == nil {
		t.Fatalf("loopback instance switch failed: %v", err)
	}
	if manager.Current() == original || len(manager.Names()) != before+1 {
		t.Fatal("instance switch did not create a session profile")
	}
	if _, err := manager.SwitchInstance("http://192.0.2.4:19002"); err == nil {
		t.Fatal("instance switch admitted a non-loopback local-admin target")
	}
	if manager.Current() == "" || manager.CurrentProfile().TokenEnv != "INSTANCE_SWITCH_TOKEN" {
		t.Fatal("instance switch lost the credential reference instead of reusing it")
	}
}
