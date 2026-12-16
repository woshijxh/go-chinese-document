package main

import "testing"

func TestSkippedBy(t *testing.T) {
	excludes := splitExcludes(" mocks, tests/ ")
	for _, rel := range []string{"mocks", "mocks/http", "tests", "tests/http"} {
		if !skippedBy(rel, excludes) {
			t.Errorf("skippedBy(%q) = false, want true", rel)
		}
	}
	for _, rel := range []string{"", ".", "mock", "testsuite", "database/tests"} {
		if skippedBy(rel, excludes) {
			t.Errorf("skippedBy(%q) = true, want false", rel)
		}
	}
}
