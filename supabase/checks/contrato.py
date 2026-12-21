"""Verificação estática local. Não executa SQL nem abre a configuração do aplicativo."""
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[2]


def read(path):
    return (ROOT / path).read_text(encoding="utf-8")


DDL = re.sub(r"--[^\n]*", "", read("supabase/drafts/telei_sync.sql"))
SQL = " ".join(DDL.lower().split())
CLIENT = read("src/supabase/account.rs")
TABLES = ("telei_profiles", "telei_preferences")


class Contract(unittest.TestCase):
    def test_columns_and_upsert(self):
        self.assertIn("resolution=merge-duplicates,return=minimal", CLIENT)
        for table in TABLES:
            with self.subTest(table=table):
                body = DDL.split(f"create table public.{table} (")[1].split("\n);")[0]
                cols = re.findall(r"^    (\w+) (?:uuid|smallint|text|boolean)\b", body, re.M)
                fields = re.search(rf'"{table}",\s*"([^"]+)"', CLIENT).group(1)
                self.assertEqual(cols, fields.split(","))
                self.assertIn("user_id uuid primary key references auth.users(id) on delete cascade", body)
                for field in cols[1:]:
                    self.assertRegex(body, rf"\b{field} (?:smallint|text|boolean) not null\b")

    def test_grants(self):
        names = ", ".join("public." + name for name in TABLES)
        self.assertIn(f"revoke all on {names} from public, anon, authenticated;", SQL)
        self.assertEqual(re.findall(r"\bgrant [^;]+;", SQL),
                         [f"grant select, insert, update on {names} to authenticated;"])

    def test_policies(self):
        owner = "((select auth.uid()) = user_id)"
        clauses = [
            f"select to authenticated using {owner}",
            f"insert to authenticated with check {owner}",
            f"update to authenticated using {owner} with check {owner}",
        ]
        for name in TABLES:
            self.assertIn(f"alter table public.{name} enable row level security;", SQL)
        expected = [f"public.{name} for {clause}" for name in TABLES for clause in clauses]
        self.assertCountEqual(re.findall(r"create policy \w+ on ([^;]+);", SQL), expected)
        self.assertNotIn("disable row level security", SQL)

    def test_transactions(self):
        self.assertTrue(SQL.startswith("begin;") and SQL.endswith("commit;"))
        self.assertNotIn("drop table", SQL)
        check = read("supabase/checks/isolamento.sql").lower()
        self.assertTrue(check.strip().endswith("rollback;"))
        self.assertNotIn("commit;", check)
        for role in ("anon", "authenticated"):
            self.assertIn(f"set local role {role}", check)
        self.assertIn("uuid_conta_a", check)
        self.assertIn("uuid_conta_b", check)


if __name__ == "__main__":
    unittest.main(verbosity=2)
