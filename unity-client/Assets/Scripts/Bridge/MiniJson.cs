using System;
using System.Collections.Generic;
using System.Globalization;
using System.Text;

namespace DarkColony.Bridge
{
    /// <summary>Tiny dependency-free JSON reader for FFI JSON. Objects -> Dictionary&lt;string,object&gt;, arrays -> List&lt;object&gt;, numbers -> double.</summary>
    public static class MiniJson
    {
        public static object Deserialize(string json)
        {
            if (string.IsNullOrEmpty(json)) return null;
            int i = 0;
            return new Parser(json).ParseValue(ref i);
        }

        private sealed class Parser
        {
            private readonly string _s;
            public Parser(string s) { _s = s; }
            private void Ws(ref int i) { while (i < _s.Length && char.IsWhiteSpace(_s[i])) i++; }
            public object ParseValue(ref int i)
            {
                Ws(ref i); if (i >= _s.Length) return null;
                char c = _s[i];
                if (c == '{') return ParseObject(ref i);
                if (c == '[') return ParseArray(ref i);
                if (c == '"') return ParseString(ref i);
                if (c == 't' && Match(ref i, "true")) return true;
                if (c == 'f' && Match(ref i, "false")) return false;
                if (c == 'n' && Match(ref i, "null")) return null;
                return ParseNumber(ref i);
            }
            private bool Match(ref int i, string word) { if (i + word.Length > _s.Length || string.CompareOrdinal(_s, i, word, 0, word.Length) != 0) return false; i += word.Length; return true; }
            private Dictionary<string, object> ParseObject(ref int i)
            {
                var d = new Dictionary<string, object>(); i++; Ws(ref i); if (i < _s.Length && _s[i] == '}') { i++; return d; }
                while (i < _s.Length)
                {
                    Ws(ref i); string key = ParseString(ref i); Ws(ref i); if (i < _s.Length && _s[i] == ':') i++; d[key] = ParseValue(ref i); Ws(ref i);
                    if (i < _s.Length && _s[i] == ',') { i++; continue; } if (i < _s.Length && _s[i] == '}') { i++; break; } break;
                }
                return d;
            }
            private List<object> ParseArray(ref int i)
            {
                var a = new List<object>(); i++; Ws(ref i); if (i < _s.Length && _s[i] == ']') { i++; return a; }
                while (i < _s.Length)
                {
                    a.Add(ParseValue(ref i)); Ws(ref i);
                    if (i < _s.Length && _s[i] == ',') { i++; continue; } if (i < _s.Length && _s[i] == ']') { i++; break; } break;
                }
                return a;
            }
            private string ParseString(ref int i)
            {
                if (i >= _s.Length || _s[i] != '"') return ""; i++; var sb = new StringBuilder();
                while (i < _s.Length)
                {
                    char c = _s[i++]; if (c == '"') break;
                    if (c != '\\') { sb.Append(c); continue; }
                    if (i >= _s.Length) break; char e = _s[i++];
                    switch (e)
                    {
                        case '"': sb.Append('"'); break; case '\\': sb.Append('\\'); break; case '/': sb.Append('/'); break;
                        case 'b': sb.Append('\b'); break; case 'f': sb.Append('\f'); break; case 'n': sb.Append('\n'); break; case 'r': sb.Append('\r'); break; case 't': sb.Append('\t'); break;
                        case 'u': if (i + 4 <= _s.Length) { sb.Append((char)Convert.ToInt32(_s.Substring(i, 4), 16)); i += 4; } break;
                        default: sb.Append(e); break;
                    }
                }
                return sb.ToString();
            }
            private object ParseNumber(ref int i)
            {
                int start = i; while (i < _s.Length && "-+0123456789.eE".IndexOf(_s[i]) >= 0) i++;
                if (start == i) { i++; return 0d; }
                double.TryParse(_s.Substring(start, i - start), NumberStyles.Float, CultureInfo.InvariantCulture, out double v); return v;
            }
        }
    }

    public static class JsonValues
    {
        public static Dictionary<string, object> Obj(object value) { return value as Dictionary<string, object>; }
        public static List<object> Arr(object value) { return value as List<object>; }
        public static string Str(Dictionary<string, object> d, string key, string fallback = "") { return d != null && d.TryGetValue(key, out var v) && v != null ? Convert.ToString(v, CultureInfo.InvariantCulture) : fallback; }
        public static double Num(Dictionary<string, object> d, string key, double fallback = 0.0) { return d != null && d.TryGetValue(key, out var v) && v is IConvertible ? Convert.ToDouble(v, CultureInfo.InvariantCulture) : fallback; }
        public static int Int(Dictionary<string, object> d, string key, int fallback = 0) { return (int)Math.Round(Num(d, key, fallback)); }
        public static bool Bool(Dictionary<string, object> d, string key, bool fallback = false) { return d != null && d.TryGetValue(key, out var v) && v is bool b ? b : fallback; }
        public static Dictionary<string, object> Child(Dictionary<string, object> d, string key) { return d != null && d.TryGetValue(key, out var v) ? v as Dictionary<string, object> : null; }
        public static List<object> ChildArr(Dictionary<string, object> d, string key) { return d != null && d.TryGetValue(key, out var v) ? v as List<object> : null; }
    }
}
