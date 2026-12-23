// The text of WebAssembly as words in parentheses: *.wat, *.wast and components.
//
// It does not know what may be written where. A grammar that does loses the colours of most
// of a file at the first thing it has not heard of, and WebAssembly gets new instructions all
// the time. What a word is, is said in highlights.scm. So no text is an error here, also one
// that is being typed: a ) too many is taken as it is, and a ( that is not closed goes to the
// end of the file.
//
// The lists, and `named`, are there for speed: with only a row of words, each letter typed
// takes the whole file again.

// The characters of a name, without the = that parts offset=4.
const LETTER = "[0-9A-Za-z!#$%&'*+\\-./:<>?@\\\\^_`|~]";
const STRING = '"([^"\\\\\\n]|\\\\[^\\n])*"';
const DIGITS = "[0-9][0-9_]*";
const HEX = "[0-9A-Fa-f][0-9A-Fa-f_]*";

module.exports = grammar({
  name: "wat",

  // Comments in comments need counting, and the end of the file cannot be written: scanner.c.
  externals: $ => [$.block_comment, $._end_of_file],
  extras: $ => [/\s/, $.line_comment, $.block_comment],

  rules: {
    text: $ => repeat(choice($._piece, ")")),
    list: $ => seq("(", repeat($._piece), choice(")", $._end_of_file)),
    _piece: $ => choice(
      $.list, "=", $.string, $.name, $.annotation, $.number, $.word, $.named, $.other,
    ),
    // A word and the name after it, call $add: what the name is of depends on the word.
    named: $ => prec(1, seq($.word, $.name)),

    line_comment: _ => /;;[^\n]*/,
    string: _ => new RegExp(STRING),
    // $add, and $"any text".
    name: _ => new RegExp(`\\$(${STRING}|(${LETTER}|=)+)`),
    // The @custom of (@custom ...).
    annotation: _ => new RegExp(`@(${STRING}|(${LETTER}|=)+)`),
    number: _ => new RegExp(
      `[+-]?(${DIGITS}(\\.(${DIGITS})?)?([eE][+-]?${DIGITS})?`
      + `|0x${HEX}(\\.(${HEX})?)?([pP][+-]?${DIGITS})?`
      + `|inf|nan(:(0x${HEX}|canonical|arithmetic))?)`),
    word: _ => new RegExp(`[a-z]${LETTER}*`),
    // Whatever is left: a quote that is not closed, a word that is none.
    other: _ => new RegExp(`${LETTER}+|[^\\s()=]`),
  },
});
