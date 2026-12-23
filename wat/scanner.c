// What the grammar cannot say: (; a comment (; in another ;) ;), which needs counting, and
// the end of the file, where the lists that are still open end.
#include "tree_sitter/parser.h"

// As in `externals` of grammar.js.
enum { BLOCK_COMMENT, END_OF_FILE };

void *tree_sitter_wat_external_scanner_create(void) { return 0; }
void tree_sitter_wat_external_scanner_destroy(void *scanner) {}
unsigned tree_sitter_wat_external_scanner_serialize(void *scanner, char *buffer) { return 0; }
void tree_sitter_wat_external_scanner_deserialize(void *scanner, const char *buffer,
                                                  unsigned length) {}

// A comment that is not closed goes to the end of the file too.
bool tree_sitter_wat_external_scanner_scan(void *scanner, TSLexer *lexer, const bool *valid) {
    while (lexer->lookahead == ' ' || (lexer->lookahead >= '\t' && lexer->lookahead <= '\r')) {
        lexer->advance(lexer, true);
    }
    if (lexer->eof(lexer)) {
        lexer->result_symbol = END_OF_FILE;
        return valid[END_OF_FILE];
    }
    if (lexer->lookahead != '(') return false;
    lexer->advance(lexer, false);
    if (lexer->lookahead != ';') return false;
    lexer->advance(lexer, false);
    unsigned open = 1;
    while (open > 0 && !lexer->eof(lexer)) {
        int32_t last = lexer->lookahead;
        lexer->advance(lexer, false);
        if (last == '(' && lexer->lookahead == ';') {
            open++;
        } else if (last == ';' && lexer->lookahead == ')') {
            open--;
        } else {
            continue;
        }
        lexer->advance(lexer, false);
    }
    lexer->result_symbol = BLOCK_COMMENT;
    return true;
}
