#!/usr/bin/env python3
import sys

ANSI_BOLD  = '\033[1m'
ANSI_CYAN  = '\033[96m'
ANSI_DIM   = '\033[2m'
ANSI_RESET = '\033[0m'


def main():
    if len(sys.argv) < 2:
        print(f"usage: python main.py <file.fx>")
        sys.exit(1)

    path = sys.argv[1]
    try:
        with open(path) as f:
            source = f.read()
    except FileNotFoundError:
        print(f"error: file not found: {path}")
        sys.exit(1)

    print(f"\n{ANSI_BOLD}{'═'*55}{ANSI_RESET}")
    print(f"{ANSI_BOLD}  FLUX LANGUAGE  v0.1{ANSI_RESET}  {ANSI_DIM}probabilistic · typed · agent-first{ANSI_RESET}")
    print(f"{ANSI_BOLD}{'═'*55}{ANSI_RESET}")
    print(f"\n  {ANSI_DIM}source: {path}{ANSI_RESET}")

    from src.lexer import Lexer, LexError
    from src.parser import Parser, ParseError
    from src.checker import Checker, CheckError
    from src.runtime import Runtime

    try:
        tokens = Lexer(source).tokenize()
    except LexError as e:
        print(f"\n[LEX ERROR] {e}")
        sys.exit(1)

    try:
        program = Parser(tokens).parse()
    except ParseError as e:
        print(f"\n[PARSE ERROR] {e}")
        sys.exit(1)

    try:
        Checker(program).check()
    except CheckError as e:
        print(f"\n[CHECK FAILED] {e}")
        sys.exit(1)

    try:
        Runtime(program).run()
    except Exception as e:
        print(f"\n[RUNTIME ERROR] {e}")
        sys.exit(1)

    print(f"\n{ANSI_BOLD}{'═'*55}{ANSI_RESET}\n")


if __name__ == '__main__':
    main()
