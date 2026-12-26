# Chapter 4: Operators and Core Keywords

Chapter 3 gave you lists. This chapter gives you the tools to work on them: ask whether two values are the same, take a list apart and put it together again, add it up, find things in it, sort it and cut it. Most of these tools are **keywords**, ordinary words such as `first` and `sum` that O provides, and the rest are single-character verbs such as `|`, `^` and `_`. Its examples come from *Q for Mortals* 3e, with the sections cited, so you can read the two side by side.

Everything here is in q. Where O does something different, the difference is stated where the feature is introduced, and the examples below are run against the interpreter, so what you read is what you get.

## Keywords and Verbs

You already know how to apply a keyword like `til`: write the name, and it takes **everything to its right** as its argument. Most keywords in this chapter work that way:
```
oxidedb> first 1 2 3
1
oxidedb> first 1 2 3 + 10
11
oxidedb> sum 1 + til 4
10
```
A few keywords sit **between** two values, like a verb. `in`, `except`, `inter`, `union`, `within`, `div` and `mod` are written this way, and the left argument is the value on their left. Each of them can also be written with brackets, as a call with two arguments:
```
oxidedb> 2 in 1 2 3
1b
oxidedb> in[2;1 2 3]
1b
oxidedb> 7 div 2
3
oxidedb> div[7;2]
3
```
The right-to-left rule is the same as for every verb: the right argument of `in` is everything to its right.
```
oxidedb> 3 in 1+til 3
1b
```
A keyword on its own is not yet a value you can print. In q, typing `div` shows `div`; in O it is a `'nyi` error:
```
oxidedb> div
'nyi: div as a value
```
The single-character verbs of this chapter (`~ | & ^ _ ? @ $`) behave like `+` and `,`: they sit between two values, take everything to their right, and have no precedence.

## Match (`~`)

*Q for Mortals* 3e, Ch 4 §4.2. `x~y` asks whether `x` and `y` are **the same value**: the same type, the same length and the same items. Where `=` compares item by item and answers with a boolean for every item, match looks at the whole of both sides and always answers with one boolean:
```
oxidedb> 1 2 3 = 1 2 3
111b
oxidedb> 1 2 3 ~ 1 2 3
1b
oxidedb> 1 2 3 = 1 2
'length
oxidedb> 1 2 3 ~ 1 2
0b
```
Match is strict about type. A long is not a float, a symbol is not a string, and an atom is not a one-item list:
```
oxidedb> 42~40+2
1b
oxidedb> 42~42f
0b
oxidedb> 42f~42.0
1b
oxidedb> 42~`42
0b
oxidedb> `42~"42"
0b
oxidedb> "a"~enlist "a"
0b
```
Order matters, and so does the shape of a nested list, but a general list that collapses to a vector (Chapter 3) is that vector, so these match:
```
oxidedb> 4 2~2 4
0b
oxidedb> (4 2)~(4;2*1)
1b
oxidedb> (1;2)~1 2
1b
oxidedb> (1;2 3 4)~(1;(2;3;4))
1b
oxidedb> (1 2;3 4)~(1;2 3 4)
0b
```
The empty general list and an empty long vector are different values, and `()` is not the same as a list that holds it. Parentheses around one value do nothing, so `42~(42)` is true:
```
oxidedb> ()~0#0
0b
oxidedb> (())~enlist ()
0b
oxidedb> 42~(42)
1b
```
A null matches a null, and `0f` matches `-0f`, as in q:
```
oxidedb> 0N~0N
1b
oxidedb> 0n~0n
1b
oxidedb> 0f~-0f
1b
```
The book's example `42~42h` compares a long with a short integer. O has no short type and no `h` suffix, so that line is a parse error (in q it is `0b`):
```
oxidedb> 42~42h
'parse: invalid literal: 42h...
```

## Not and Null

*Q for Mortals* 3e, Ch 4 §4.3.2 and Ch 2 §2.7.4. Two keywords ask a yes-or-no question of every item and answer with booleans. `not` asks whether an item is **zero**: it is `1b` for `0` and `0b` for every other number. The word is misleading, because `not 42` is not a logical negation of anything; it is the test for zero:
```
oxidedb> not 0
1b
oxidedb> not 42
0b
oxidedb> not 0b
1b
oxidedb> not 1b
0b
oxidedb> not 98.6
0b
oxidedb> not 0 1 2
100b
```
Only the NUL character (`"\000"`) is zero; any other character is not, even a blank one:
```
oxidedb> not "*"
0b
oxidedb> not " "
0b
oxidedb> not "\000"
1b
oxidedb> not "a\000b"
010b
```
The book also writes `not 0xff` (a byte). O has no byte type, so that is a parse error, where q answers `0b`:
```
oxidedb> not 0xff
'parse: invalid literal: 0x...
```
`null` asks whether an item is the null of its type. It works item by item, so a vector gives a boolean vector:
```
oxidedb> null 42
0b
oxidedb> null 1 0N 3
010b
oxidedb> null 0n
1b
oxidedb> null `a`
01b
oxidedb> null " "
1b
oxidedb> null ""
`boolean$()
```
The last answer is an empty boolean vector: the empty string has no items to ask about.

## First, Last, Reverse and Raze

*Q for Mortals* 3e, Ch 3 §3.1.2, Ch 6 §6.7.1 and §6.7.6. `first` and `last` give the first and the last item of a list, and an atom is its own first and last item. They answer with the null of the type for an empty vector:
```
oxidedb> first 1 2 3
1
oxidedb> last 1 2 3
3
oxidedb> first 5
5
oxidedb> first (1; 2; 3)
1
oxidedb> last (1; 2; 3)
3
oxidedb> first (1 2;3)
1 2
oxidedb> first 0#0
0N
oxidedb> last 0#0
0N
```
The first item of an empty general list is a generic null in q (`::`, which q prints as nothing). O has no generic null yet, so the two keywords report it:
```
oxidedb> first ()
'nyi: generic null
```
`reverse` turns a list around. An atom is unchanged, a string is reversed character by character, and a general list is reversed item by item:
```
oxidedb> reverse 1 2 3
3 2 1
oxidedb> reverse 5
5
oxidedb> reverse "live"
"evil"
oxidedb> reverse ("life"; "the"; "universe"; "and"; "everything")
"everything"
"and"
"universe"
"the"
"life"
```
O's characters are whole Unicode characters, so a multi-byte character stays in one piece. q 4.1 reverses the bytes of the string and breaks the character apart (`reverse "aéb"` there is `"b\251\303a"`):
```
oxidedb> reverse "aéb"
"béa"
```
`raze` joins the items of a list end to end, one level down. It is how a list of lists becomes one list. Joining items of different types gives a general list, as `,` does in Chapter 3:
```
oxidedb> raze (1 2;3 4)
1 2 3 4
oxidedb> raze (1 2;`a)
1
2
`a
oxidedb> raze ((1 2 3; 4 5); (100 200; 300 400 500))
1 2 3
4 5
100 200
300 400 500
oxidedb> raze 1 2
1 2
oxidedb> raze 5
,5
```
The third example is the book's: the outer list holds two lists of two vectors each, and `raze` removes one level, so the result is a list of four vectors.

## Where and Til on Booleans

*Q for Mortals* 3e, Ch 3 §3.12.1 and §3.12.3. `where` turns a boolean vector into the **positions** of its `1b` items, which is how you ask a comparison for the indexes of the matches:
```
oxidedb> where 101010b
0 2 4
oxidedb> v:5 3 9 1
oxidedb> where v > 2
0 1 2
```
Given a vector of non-negative counts, `where` repeats each position that many times:
```
oxidedb> where 2 0 1
0 0 2
```
It needs a vector. A single boolean is a `'type` error (`where enlist 1b` is `,0`), and so is a float vector. A negative count is `'limit`, as in q:
```
oxidedb> where 1b
'type
oxidedb> where enlist 1b
,0
oxidedb> where -1 2
'limit: negative count
```
Both `where` and the take of Chapter 3 refuse a result of more than 10,000,000 items. q 4.1 answers `where 3#1000000000000` with `'limit`; O reports `'domain`, as it does for every operation whose result would be too large:
```
oxidedb> where 3#1000000000000
'domain
```
`til` also takes a boolean: `til 1b` is `,0` and `til 0b` is the empty long vector, as in q.
```
oxidedb> til 1b
,0
oxidedb> til 0b
`long$()
oxidedb> 1+til 10
1 2 3 4 5 6 7 8 9 10
oxidedb> -5+4*til 3
-5 -1 3
```

## Sum, Product, Minimum, Maximum and Average

*Q for Mortals* 3e, Ch 1 §1.11 and Ch 3 §3.4.5. Five keywords collapse a list to one value. `sum` adds the items, `prd` multiplies them, `min` and `max` pick the smallest and the largest, and `avg` is the mean:
```
oxidedb> sum 1 2 3
6
oxidedb> sum 1+til 10
55
oxidedb> prd 1+til 10
3628800
oxidedb> max 20 10 40 30
40
oxidedb> min 20 10 40 30
10
oxidedb> L2:40 50
oxidedb> sum L2
90
```
An atom is its own sum, and a float among the longs makes the sum a float. A null in a vector is skipped, so `sum 1 0N 3` is `4`:
```
oxidedb> sum 5
5
oxidedb> sum 1 2.5
3.5
oxidedb> sum 1 0N 3
4
```
This answers the question from Chapter 3: how many entries of a comparison are true? A boolean counts as `0` or `1`, so add them up:
```
oxidedb> sum 1 2 3 > 1
2
```
(In q, `sum 101b` is `2i`, an int, and O has no int type, so its answer is the long `2`.)

An empty list gives the **identity** of the operation: `0` for a sum, `1` for a product, and the extreme value for `min` and `max`, so that any item wins against it. These are the infinities, `-0W` and `0W` for longs and `-0w` for floats:
```
oxidedb> sum 0#0
0
oxidedb> prd 0#0
1
oxidedb> max 0#0
-0W
oxidedb> min 0#0
0W
oxidedb> max 0#0f
-0w
```
`max` and `min` skip nulls over a vector, so `max 0N 1` is `1`, and on a string they give a character. Over a general list, the items are combined with `|` and `&`, where a null is the lowest value. `avg` always answers with a float, and `avg` of nothing is the float null:
```
oxidedb> max 0N 1
1
oxidedb> min 0N 1
1
oxidedb> max "abc"
"c"
oxidedb> avg 1 2 3 4
2.5
oxidedb> avg 1 0N 3
2f
oxidedb> avg 0#0
0n
```
Given a general list of vectors, `sum` adds them item by item, and `min` and `max` combine them with `&` and `|` (so a null wins `min`):
```
oxidedb> sum (1 2;3 4)
4 6
oxidedb> min (1 0N;5 6)
1 0N
oxidedb> max (1 0N;5 6)
5 6
```
Symbols are not numbers, so `sum` of symbols is a `'type` error in q and in O. O treats characters the same way, where q uses their codes: `sum "ab"` is `195i` in q and `avg "ab"` is `97.5`:
```
oxidedb> sum `a`b
'type
oxidedb> sum "ab"
'type
oxidedb> avg "ab"
'type
```
Overflow is the last difference. q wraps around silently (`sum 9223372036854775806 1 1` is `0N` and `prd 9223372036854775806 2` is `-4`), and O reports `'overflow`, as `+` and `*` do. `avg` sums in floats in O, where q wraps (`avg 9223372036854775806 9223372036854775806` is `-2f` in q):
```
oxidedb> sum 9223372036854775806 1 1
'overflow
oxidedb> prd 9223372036854775806 2
'overflow
oxidedb> avg 9223372036854775806 9223372036854775806
9.223372e+18
```
Each of the five takes exactly one argument:
```
oxidedb> sum[1;2]
'rank
```

## Greater and Lesser (`|` and `&`)

*Q for Mortals* 3e, Ch 4 §4.5. Between two values, `|` gives the **larger** and `&` the **smaller**. They are atomic, like the arithmetic verbs: an atom pairs with every item and two vectors pair up item by item:
```
oxidedb> 42|43
43
oxidedb> 98.6&101.9
98.6
oxidedb> 2|0 1 2 3 4
2 2 2 3 4
oxidedb> 1 2 3&2
1 2 2
oxidedb> 1 2 3|2
2 2 3
```
On booleans they are *or* and *and*: `1b|0b` is `1b` because `1b` is the larger. Mixed types promote as they do for arithmetic, so a boolean with a long is a long and a long with a float is a float:
```
oxidedb> 1b&0b
0b
oxidedb> 1b|0b
1b
oxidedb> 11010101b&01100101b
01000101b
oxidedb> 1b|2
2
oxidedb> 2&3.5
2f
```
Characters compare by their codes, so two strings are compared character by character:
```
oxidedb> "a"|"z"
"z"
oxidedb> "zaphod"|"arthur"
"zrthur"
oxidedb> "ab"|"ba"
"bb"
```
Nulls are the lowest value, which makes `&` return a null and `|` skip it; infinities are the extremes:
```
oxidedb> 0N&5
0N
oxidedb> 0N|5
5
oxidedb> -42&0N
0N
oxidedb> 0w|0n
0w
oxidedb> -0w&0n
0n
oxidedb> 0n|0N
0n
```
Symbols cannot be compared this way, as in q, and two vectors of different lengths do not pair:
```
oxidedb> `a|`b
'type
oxidedb> 1 2&1 2 3
'length
```
There are three differences from the book. q lets a character meet a number (`"a"|1` is `"a"`), and O keeps `'type`, as it does for the comparison verbs of Chapter 3. O has no byte type, so `42|0x2b` cannot be written. And O does not read the long infinity `0W` as a literal yet, though it prints it, so `42|0W` and `0Wi&0W` are not available either:
```
oxidedb> "a"|1
'type
oxidedb> 42|0x2b
'parse: invalid literal: 0x...
oxidedb> 42|0W
'nyi: 0W (long infinity)
```

## Fill (`^`)

*Q for Mortals* 3e, Ch 3 §3.5.2. `x^y` replaces the nulls in `y` with `x`. When `x` is an atom it is the value for every null, and when `x` is a list the null at each position is replaced by the item of `x` at the same position:
```
oxidedb> 0^1 0N 3
1 0 3
oxidedb> 0^0N
0
oxidedb> 1 2 3^0N 5 0N
1 5 3
oxidedb> L1:10 0N 30
oxidedb> L2:100 200 0N
oxidedb> L1^L2
100 200 30
```
Reading the last line: `L2` is the list with holes, and the holes are filled from `L1`, so only the third item of `L2` is filled, with `30`.

A long fill into a float list (and the other way round) gives a float list. Only the nulls of the right side are filled, so when it has none there is nothing to do:
```
oxidedb> 0f^1 0n
1 0f
oxidedb> 0^1.5 0n
1.5 0
oxidedb> `x^`a
`a
```
q fills across other types too by converting one to the other (`"a"^1 0N` is `"\001\000"` and `0^1b` is `1`). Against a non-empty right operand, O refuses every pairing except a long with a float (against an empty non-symbol vector, O returns an empty vector of the promoted type, as in q, so `"a"^0#0` is `""` and `0^0#0b` is `` `long$() ``):
```
oxidedb> "a"^1 0N
'type
oxidedb> 0^1b
'type
```

## Drop and Cut (`_`)

`n_v` with a long on the left **drops** the first `n` items of `v`, and a negative `n` drops from the end. Dropping more than there is leaves an empty list of the same type:
```
oxidedb> 2_1 2 3 4
3 4
oxidedb> -2_1 2 3 4
1 2
oxidedb> 5_1 2 3
`long$()
oxidedb> 2_"abcd"
"cd"
```
Characters are whole characters here too: `2_"é!"` drops two characters and leaves nothing, while q counts bytes and leaves `,"!"`:
```
oxidedb> 2_"é!"
""
```
With a **list** of indexes on the left, `_` **cuts** the list at those positions into pieces, and the indexes must be ascending. A descending index list is a `'domain` error:
```
oxidedb> 0 2_til 5
0 1
2 3 4
oxidedb> 2 0_til 5
'domain
```
With the list on the left and an index on the right it **removes the item** at that index:
```
oxidedb> (til 5)_2
0 1 3 4
```
The underscore needs care because it is also a legal character in a name. `x_1` is one name, so it can be assigned and read like any other. When you mean the verb after a name, put spaces around it:
```
oxidedb> x_1:3
oxidedb> x_1
3
oxidedb> w:1 2 3
oxidedb> w _ 1
1 3
oxidedb> 2 _ w
,3
```
`_x:3` is not an assignment to a name `_x`: the leading underscore is read as the verb with nothing on its left, which O does not have yet (q reports `'_`):
```
oxidedb> _x:3
'nyi: _
```

## Distinct, Find and the Set Keywords

*Q for Mortals* 3e, Ch 3 §3.9.6 and §3.12.2. `distinct` gives the different items of a list, each once, in order of first appearance. It needs a list; an atom is a `'type` error:
```
oxidedb> distinct 1 2 3 2 3 4 6 4 3 5 6
1 2 3 4 6 5
oxidedb> distinct `a`b`a
`a`b
oxidedb> distinct "mississippi"
"misp"
oxidedb> distinct 5
'type
```
`x?y` **finds** `y` in the list `x`: the answer is the position of its first occurrence, or the **length** of `x` when it is not there, which is one past the last valid index. A vector on the right gives a vector of positions:
```
oxidedb> 1001 1002 1003?1002
1
oxidedb> 1001 1002 1003?1004
3
oxidedb> 1001 1002 1003?1003 1001
2 0
oxidedb> `a`b`c?`b
1
oxidedb> "abc"?"c"
2
oxidedb> 1 0N 3?0N
1
```
Find is strict about type. A float is never found among longs, and the attempt is a `'type` error in q and in O:
```
oxidedb> 1 2 3?2f
'type
```
Two differences. In q, a **vector** on the right of a list of lists is looked up as one item (`(1 2;3 4)?1 2` is `0`) while in other lists it is looked up item by item; O has no rule for telling the cases apart yet and reports it. And `n?x` with a number on the left is q's roll, random numbers, which O does not have:
```
oxidedb> (1 2;3 4)?1 2
'nyi: a vector against a list of lists
oxidedb> 3?10
'nyi: roll
```
`in` asks of every item on the left whether it is in the list on the right, and answers with booleans. `except` removes items, `inter` keeps the items found in both lists, and `union` joins two lists and drops the repeats:
```
oxidedb> 2 in 1 2 3
1b
oxidedb> 1 4 in 1 2 3
10b
oxidedb> `a in `a`b
1b
oxidedb> 1 2 3 2 except 2
1 3
oxidedb> 1 2 3 inter 2 3 4
2 3
oxidedb> 1 2 union 2 3
1 2 3
```
Types are strict here as well: `2f in 1 2 3` is `'type` in q and in O. q lets `except` and `inter` take a float atom against longs (`except[1 2 3;2f]` is `1 3` and `inter[1 2 3;2f]` is `,2`), which O refuses with the same `'type`:
```
oxidedb> 2f in 1 2 3
'type
oxidedb> except[1 2 3;2f]
'type
oxidedb> inter[1 2 3;2f]
'type
```
`x within y` asks whether `x` lies between the two items of `y`, ends included. `y` must hold exactly two items:
```
oxidedb> 5 within 1 10
1b
oxidedb> 1 5 11 within 1 10
110b
oxidedb> 1 2 within 1 10 20
'length
```

## Sorting

*Q for Mortals* 3e, Ch 8 §8.8.1. Four keywords sort. `asc` and `desc` return the list sorted up and down, and `iasc` and `idesc` return the **positions** that would sort it, which are the better tool when you have two lists that must stay in step:
```
oxidedb> asc 3 1 2
1 2 3
oxidedb> desc 3 1 2
3 2 1
oxidedb> iasc 3 1 2
1 2 0
oxidedb> idesc 3 1 2
0 2 1
```
Indexing by `iasc` is the same as `asc`:
```
oxidedb> w:5 3 9 1
oxidedb> w[iasc w]
1 3 5 9
oxidedb> asc w
1 3 5 9
```
Nulls sort lowest, symbols and strings sort by character, and items that are equal keep the order they had, so `idesc 2 1 2 1` is `0 2 1 3`:
```
oxidedb> asc 2 0N 1
0N 1 2
oxidedb> asc `b`a
`a`b
oxidedb> asc "cab"
"abc"
oxidedb> idesc 2 1 2 1
0 2 1 3
```
In q, `asc` marks its result as sorted, with the attribute `` `s# ``, and the console shows it: `asc 2 1 8 4` prints `` `s#1 2 4 8 ``. O has no attributes, so it prints the sorted list alone.

A list of lists is sorted row by row, the first item deciding, then the second, and a shorter list comes before a longer one that starts the same way:
```
oxidedb> asc (3 1;1 2;1 1)
1 1
1 2
3 1
oxidedb> iasc (3 1;1 2;1 1)
2 1 0
oxidedb> asc ("abc";"abd";"ab")
"ab"
"abc"
"abd"
```
Sorting an atom is a `'rank` error, and sorting nothing gives nothing:
```
oxidedb> asc 5
'rank
oxidedb> asc ()
oxidedb> iasc ()
`long$()
```
When the items of a general list differ in type, q is inconsistent: ``asc (1;`a)`` returns the list unchanged, ``asc (`a;1)`` is a `'type` error and ``iasc (1;`a)`` is `0 1`. O sorts a general list when all items have the same type code, and refuses any other mix with `'nyi: sort of a mixed list`:
```
oxidedb> asc (1;`a)
'nyi: sort of a mixed list
```

## Indexing at Depth and `@`

*Q for Mortals* 3e, Ch 3 §3.8 and §3.9. A general list can hold lists, and an index can go through all the levels at once. `L[1][2][0]` indexes three times, and `L[1;2;0]` is the same walk written as one bracket with an index per level, from the outside in:
```
oxidedb> L:(1; (100; 200; (1000; 2000; 3000; 4000)))
oxidedb> L[1][2][0]
1000
oxidedb> L[1;2;0]
1000
```
A list of lists is a matrix, and then `m[row;column]` is the item:
```
oxidedb> m:((11; 12; 13; 14); (21; 22; 23; 24); (31; 32; 33; 34))
oxidedb> m[0;0]
11
oxidedb> m[0;1]
12
oxidedb> m[1;2]
23
```
An index can be a vector at any level: `m[0 1;0]` takes the first item of the first two rows:
```
oxidedb> m[0 1;0]
11 21
```
Out of range gives a null, as with a single index, and more indexes than there are levels is a `'type` error:
```
oxidedb> (1 2;3 4)[5;0]
0N
oxidedb> (1 2;3 4)[0;0;0]
'type
oxidedb> 1 2 3[0;0]
'type
```
A symbol index into a general list is a `'type` error in O, as for a single index. q reads it as out of range, and `(1 2;3 4)[`a;0]` is `0N` there:
```
oxidedb> (1 2;3 4)[`a;0]
'type
```
An empty position, as in `m[1;]` for a whole row or `m[;3]` for a whole column, is not supported yet:
```
oxidedb> m[1;]
'nyi: elided argument
oxidedb> m[;3]
'nyi: elided argument
```
`@` with two arguments is indexing written as a verb: `x@i` is `x[i]`, and `@[x;i]` is the same call with brackets. An atom still cannot be indexed:
```
oxidedb> 1 2 3@0
1
oxidedb> 1 2 3@0 2
1 3
oxidedb> @[1 2 3;0]
1
oxidedb> @[m;1]
21 22 23 24
oxidedb> 1@0
'type
```
Out of range reads are nulls, as everywhere. The three-argument `@[x;i;y]` that replaces items is not supported yet:
```
oxidedb> 1 2 3@5
0N
oxidedb> @[m;1;2]
'nyi: @
```

## Strings, Symbols and Casts

*Q for Mortals* 3e, Ch 7 §7.2 and §7.3. `string` turns a value into its text. A number becomes the digits, and a symbol becomes its characters. A one-character result is still a string, so it prints with a comma. Given a list, `string` makes one string per item:
```
oxidedb> string 42
"42"
oxidedb> string 4
,"4"
oxidedb> string `abc
"abc"
oxidedb> a:2.0
oxidedb> string a
,"2"
oxidedb> string 1 2 3
,"1"
,"2"
,"3"
oxidedb> string "string"
,"s"
,"t"
,"r"
,"i"
,"n"
,"g"
oxidedb> string (1 2 3; 10 20 30)
,"1" ,"2" ,"3"
"10" "20" "30"
```
The book writes `string 42i`. O has no `i` suffix, so that example is a parse error; the same goes for the `j` of `42j`. Use `string 42`.

`` `$ `` goes the other way and makes a **symbol** from a string. A list of strings gives a symbol vector, and a string may hold any characters, even a space:
```
oxidedb> `$"abc"
`abc
oxidedb> `$"Hello World"
`Hello World
oxidedb> `$("Life";"the";"Universe";"and";"Everything")
`Life`the`Universe`and`Everything
```
The same `$` with the name of a type on its left is a **cast**, and it converts a value to that type. Three types exist so far: `` `float ``, `` `long `` and `` `boolean ``. A cast is atomic, so it converts every item of a list. Casting to a float widens, and casting to a long rounds to the nearest whole number. Casting to a boolean is `0b` for zero and `1b` for everything else:
```
oxidedb> `float$42
42f
oxidedb> `float$1 2
1 2f
oxidedb> `long$12.345
12
oxidedb> `long$1.5 2.5
2 3
oxidedb> `boolean$0 1 2
011b
oxidedb> `boolean$0.0
0b
oxidedb> `boolean$123
1b
oxidedb> `boolean$-12.345
1b
```
A number or other value on the left of `$`, or nothing on the left, is an error:
```
oxidedb> 1$2
'type
oxidedb> 1.5$2
'type
oxidedb> $1
'$
```
Every other cast is `'nyi: cast`. q does them, with other results: `` `a$1 `` is `'a` there (an enumeration), `` `long$"a" `` is `97` and `` `long$`a `` is a `'type` error. The book warns that `` `symbol$"abc" `` is an error and `` `$"abc" `` is the way to make a symbol; in q it is a `'type` error and in O it is `'nyi`:
```
oxidedb> `symbol$"abc"
'nyi: cast
oxidedb> `a$1
'nyi: cast
oxidedb> "j"$1
'nyi: cast
oxidedb> "J"$"42"
'nyi: cast
oxidedb> `long$"a"
'nyi: cast
```

## Integer Division and Remainder (`div` and `mod`)

*Q for Mortals* 3e, Ch 4 §4.8.1. Chapter 1 showed `%`, which always gives a float. `div` is the division that gives the whole part, rounded **down**, and `mod` is what is left over. They are infix keywords, so the left side is everything to the value's left:
```
oxidedb> 7 % 2
3.5
oxidedb> 7 div 2
3
oxidedb> 7 mod 2
1
oxidedb> -7 div 2
-4
oxidedb> -7 mod 2
1
oxidedb> -7 mod 3
2
```
Rounding down is why `-7 div 2` is `-4` and not `-3`, and why the remainder of a positive divisor is never negative. Both work item by item, like the arithmetic verbs. A negative divisor works too; the book says `7 div -2` is `0N`, but it adds that later versions of q return `-4`, and so does q 4.1:
```
oxidedb> 3 4 5 div 2
1 2 2
oxidedb> 7 div 2 3 4
3 2 1
oxidedb> 3 4 5 mod 2 3 4
1 1 1
oxidedb> 7 div -2
-4
oxidedb> 7 mod -2
-1
```
A float on either side is allowed. The type of the answer follows q 4.1: `7 div 2.5` is the long `2` while `7.5 div 2` is the float `3f`, and `mod` gives a float:
```
oxidedb> 7 div 2.5
2
oxidedb> 7.5 div 2
3f
oxidedb> 7 mod 2.5
2f
oxidedb> -7 mod 2.5
0.5
```
Dividing by zero is not an error: both answer with the null, as in q.
```
oxidedb> 7 div 0
0N
oxidedb> 7 mod 0
0N
```

## Unfinished Business

Some things that look as though they should work are not supported yet. Each gives a clear error rather than a wrong answer. Most have appeared above:

- the generic null: `first ()` and `last ()`
- random numbers: `3?10`
- depth indexes with an empty position (`m[1;]`), and replacing items with the three-argument `@`
- casts to any type other than `` `float ``, `` `long `` and `` `boolean ``, and the conditional `$[c;t;f]`
- sorting a general list whose items do not all have the same type code
- the literals `0W`, `0x2b` (a byte), `42h`, `42i` and `42j`

## Exercises

1. With `v:5 3 9 1`, write the expressions for the largest item, the position of the largest item (hint: `max` and `?`), and the items in descending order.
2. Predict `1 2 3 ~ 1 2 3` and `1 2 3 ~ 1 2 3f`, then run them. Why is the second false?
3. What is `1 2 3 = 1 2` and what is `1 2 3 ~ 1 2`? Which one is an error?
4. Predict `not 5`, `not 0` and `not 0 1 2`. Then say what `null 0 0N` is.
5. With `v:3 7 1 9 4`, count the items greater than 4 without using `count` (hint: a comparison and `sum`).
6. Write the positions of the items greater than 4 in `v`, then use them to index `v`.
7. Predict `first 1 2 3 + 10` and `(first 1 2 3) + 10`. Which one adds first?
8. What does `raze (1 2;3 4)` print? What does `raze (1 2;`a)` print, and why does it print one item per line?
9. What is `7|3`, and what is `7&3`? Predict `1 5 2 | 3 3 3` and `"abc" & "bbb"`.
10. With `x:1 0N 3 0N`, predict `0^x` and `10 20 30 40^x`, then run them.
11. Predict `3_til 6`, `-3_til 6` and `(til 6)_0`. Which of the three removes one item?
12. Why is `x_1:3` an assignment to a name and `x _ 1` not?
13. Predict `distinct 3 1 3 2 1`, `3 1 3 2 1?2` and `3 1 3 2 1?7`.
14. Predict `1 2 3 4 except 2 3`, `1 2 3 4 inter 3 4 5` and `1 2 union 2 3`, then run them.
15. With `w:4 8 15 16 23 42`, write the expression for the items between 10 and 20, ends included (hint: `within`).
16. Predict `asc 3 1 2`, `iasc 3 1 2` and `idesc 3 1 2`. Which two give positions?
17. With `m:(1 2 3;4 5 6;7 8 9)`, write the expression for the middle item of the middle row, then for the first column (hint: indexes can be vectors).
18. What does `string 12` print? What does `string 1` print, and why does it differ?
19. Predict `` `long$2.5 `` and `` `long$1.4 1.5 1.6 ``, then `` `boolean$0 0.1 -3 ``. Run them.
20. Predict `7 div 2`, `-7 div 2`, `7 mod 3` and `-7 mod 3`. Rewrite `7 div 2` with `%` and a cast (hint: `` `long$ ``). Why does the rewrite give `4`, not `3`?

## Key Takeaways

- `x~y` is one boolean for a whole-value comparison: same type, same length, same items; `=` compares item by item and `1 2 3 = 1 2` is an error where `1 2 3 ~ 1 2` is `0b`
- `not` tests for zero and `null` for the null of the type; both work item by item; there is no byte type, so `0xff` is a parse error
- `first`, `last`, `reverse` and `raze` reshape a list; `first` and `last` of an empty vector are the typed null, and of an empty general list `'nyi: generic null`
- `where` turns a boolean vector into positions (a count vector into repeated positions); `til` takes a boolean
- `sum`, `prd`, `min`, `max` and `avg` collapse a vector to one value, skipping nulls, with the identity for an empty vector; over a general list, `min` and `max` combine items with `&` and `|`, where a null is the lowest value; `sum`, `prd` and `avg` refuse characters and symbols (`'type`), `min` and `max` compare characters and refuse a symbol vector (`'type`), overflow is `'overflow`, and `avg` is always a float
- `|` is the larger and `&` the smaller, item by item; on booleans they are *or* and *and*; there is no `0W` literal and no byte
- `d^x` replaces the nulls of `x` with `d`; across types with a non-empty `x`, O accepts only a long with a float (against an empty non-symbol vector, O returns a typed empty vector, as in q)
- `n_v` drops `n` items (negative from the end), `0 2_v` cuts at ascending indexes, `v_i` removes one item; write spaces around `_` after a name
- `distinct` keeps the first of each; `x?y` finds the first position and gives the length for a miss; `in`, `except`, `inter` and `union` are infix keywords; `x within y` is inclusive and wants exactly two bounds in `y`
- `asc` and `desc` sort, `iasc` and `idesc` give the positions that would sort, equal items keep their order, nulls are lowest, `asc` prints no `` `s# ``, and a general list sorts when all items have the same type code (`'nyi: sort of a mixed list` otherwise)
- `L[a;b;c]` indexes level by level, `x@i` and `@[x;i]` index a list, out of range is a null, `m[1;]` is not supported yet
- `string` makes text (a one-character string prints with a comma), `` `$ `` makes a symbol from a string, and `` `float$ ``, `` `long$ `` and `` `boolean$ `` cast item by item
- `div` rounds down, `mod` is the matching remainder, and dividing by zero gives the null
- Everything here works through lists and general lists; the differences from q are named where the feature appears
