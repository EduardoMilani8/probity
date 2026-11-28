import io
import json

from probity_engine import ai


def _no_credentials(monkeypatch):
    for var in ("GEMINI_API_KEY", "ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"):
        monkeypatch.delenv(var, raising=False)
    monkeypatch.setattr(ai, "ENV_FILE", ai.ENV_FILE.with_name("does-not-exist.env"))


def test_no_headlines_means_ai_off():
    assert ai.classify([]).risk_class == 0


def test_no_credentials_means_ai_off(monkeypatch):
    _no_credentials(monkeypatch)
    a = ai.classify(["SOL rallies 3%"])
    assert a.risk_class == 0
    assert "credentials" in a.reason


def test_schema_only_allows_real_classes():
    assert ai.SCHEMA["properties"]["risk_class"]["enum"] == [1, 2, 3]
    g = ai.GEMINI_SCHEMA["properties"]["risk_class"]
    assert (g["minimum"], g["maximum"]) == (1, 3)


def test_parse_rejects_out_of_range_and_garbage():
    assert ai._parse('{"risk_class": 4, "reason": "x", "key_headlines": []}', "m").risk_class == 0
    assert ai._parse("not json", "m").risk_class == 0
    ok = ai._parse('{"risk_class": 2, "reason": "ETF flows", "key_headlines": ["a"]}', "m")
    assert (ok.risk_class, ok.reason, ok.key_headlines) == (2, "ETF flows", ["a"])


def test_gemini_is_used_when_its_key_is_set(monkeypatch):
    _no_credentials(monkeypatch)
    monkeypatch.setenv("GEMINI_API_KEY", "test-key")
    seen = {}

    def fake_urlopen(req, timeout):
        seen["url"] = req.full_url
        seen["key"] = req.get_header("X-goog-api-key")
        seen["body"] = json.loads(req.data)
        answer = {
            "candidates": [
                {
                    "finishReason": "STOP",
                    "content": {"parts": [{"text": '{"risk_class": 3, "reason": "exchange hack", "key_headlines": ["h"]}'}]},
                }
            ],
            "modelVersion": "gemini-test",
        }
        return io.BytesIO(json.dumps(answer).encode())

    monkeypatch.setattr(ai.urllib.request, "urlopen", fake_urlopen)
    a = ai.classify(["Exchange X hacked"])
    assert (a.risk_class, a.reason, a.model) == (3, "exchange hack", "gemini-test")
    assert ":generateContent" in seen["url"] and seen["key"] == "test-key"
    assert "Exchange X hacked" in seen["body"]["contents"][0]["parts"][0]["text"]


def test_gemini_blocked_answer_means_ai_off(monkeypatch):
    _no_credentials(monkeypatch)
    monkeypatch.setenv("GEMINI_API_KEY", "test-key")
    monkeypatch.setattr(
        ai.urllib.request,
        "urlopen",
        lambda req, timeout: io.BytesIO(json.dumps({"candidates": [{"finishReason": "SAFETY"}]}).encode()),
    )
    assert ai.classify(["x"]).risk_class == 0


def test_gemini_moves_to_next_model_when_busy(monkeypatch):
    _no_credentials(monkeypatch)
    monkeypatch.setenv("GEMINI_API_KEY", "test-key")
    monkeypatch.setattr(ai, "GEMINI_PAUSE_SECS", 0)
    tried = []

    def fake_urlopen(req, timeout):
        tried.append(req.full_url)
        if len(tried) == 1:
            raise ai.urllib.error.HTTPError(req.full_url, 503, "busy", {}, io.BytesIO(b"high demand"))
        answer = {
            "candidates": [
                {"finishReason": "STOP", "content": {"parts": [{"text": '{"risk_class": 1, "reason": "calm", "key_headlines": []}'}]}}
            ]
        }
        return io.BytesIO(json.dumps(answer).encode())

    monkeypatch.setattr(ai.urllib.request, "urlopen", fake_urlopen)
    a = ai.classify(["x"])
    assert a.risk_class == 1
    assert ai.GEMINI_MODELS[0] in tried[0] and ai.GEMINI_MODELS[1] in tried[1]
    assert a.model == ai.GEMINI_MODELS[1]
