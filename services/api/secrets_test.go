package main

import (
	"strings"
	"testing"
)

func TestPasswordHash(t *testing.T) {
	h, err := hashPassword("correct horse")
	if err != nil {
		t.Fatal(err)
	}
	if !verifyPassword("correct horse", h) || verifyPassword("wrong", h) || verifyPassword("correct horse", "garbage") {
		t.Fatal("password verification is wrong")
	}
}

func TestSealer(t *testing.T) {
	if _, err := newSealer("short"); err == nil {
		t.Fatal("short key accepted")
	}
	s, err := newSealer(strings.Repeat("0f", 32))
	if err != nil {
		t.Fatal(err)
	}
	a, b := s.seal("sk-secret"), s.seal("sk-secret")
	if string(a) == string(b) {
		t.Fatal("nonce reused")
	}
	if got, err := s.open(a); err != nil || got != "sk-secret" {
		t.Fatalf("open: %q %v", got, err)
	}
	a[len(a)-1] ^= 1
	if _, err := s.open(a); err == nil {
		t.Fatal("tampered value opened")
	}
}

func TestUserCode(t *testing.T) {
	c := newUserCode()
	if len(c) != 9 || c[4] != '-' || strings.ContainsAny(c, "01IOL") {
		t.Fatalf("bad user code %q", c)
	}
}
