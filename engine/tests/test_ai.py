from probity_engine import ai


def test_no_headlines_means_ai_off():
    assert ai.classify([]).risk_class == 0


def test_no_credentials_means_ai_off(monkeypatch):
    monkeypatch.delenv("ANTHROPIC_API_KEY", raising=False)
    monkeypatch.delenv("ANTHROPIC_AUTH_TOKEN", raising=False)
    monkeypatch.setattr(ai, "ENV_FILE", ai.ENV_FILE.with_name("does-not-exist.env"))
    a = ai.classify(["SOL rallies 3%"])
    assert a.risk_class == 0
    assert "credentials" in a.reason


def test_schema_only_allows_real_classes():
    assert ai.SCHEMA["properties"]["risk_class"]["enum"] == [1, 2, 3]
