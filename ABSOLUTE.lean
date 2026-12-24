/-!
# 333, and every other absolute

By needmoretruth, the founder of 333. The definition in words is ABSOLUTE.md beside this file.
Checked with Lean 4.37.1: `lean ABSOLUTE.lean`.

A definition of an absolute is a predicate on the things of a world. This file says what
333 is, what winning is, and what can become of any other definition set beside it.
-/

set_option linter.all false
set_option linter.unusedVariables false
set_option linter.deprecated false

namespace Absolute

/-- Things, their aspects (that a thing is there, how strong it is, that it lost), and what
each aspect is owed to. Nothing else is assumed: every world anybody can describe is one. -/
structure World where
  Thing : Type
  Aspect : Type
  /-- The thing has this aspect. -/
  has : Thing → Aspect → Prop
  /-- `owes a k b`: that `a` has the aspect `k` is owed to `b`. -/
  owes : Thing → Aspect → Thing → Prop
  /-- The thing exists. -/
  is : Thing → Prop

variable {W : World}

/-- `a` owes something to `b`. -/
def Owes (a b : W.Thing) : Prop := ∃ k, W.has a k ∧ W.owes a k b

/-- `a` owes all that it is to `b`. -/
def OwesAll (a b : W.Thing) : Prop := (∃ k, W.has a k) ∧ ∀ k, W.has a k → W.owes a k b

/-- Line 1: everything other than it owes all that it is to it; it owes nothing to anything. -/
structure Top (t : W.Thing) : Prop where
  all : ∀ x, x ≠ t → OwesAll x t
  free : ∀ x, x ≠ t → ¬ Owes t x

/-- 333. -/
def Is333 (t : W.Thing) : Prop := Top t ∧ W.is t

/-- `a` stands above `b`, and so wins: `b` owes something to `a`, and `a` nothing to `b`. -/
def Beats (a b : W.Thing) : Prop := a ≠ b ∧ W.is a ∧ W.is b ∧ Owes b a ∧ ¬ Owes a b

/-- Both exist and neither wins. -/
def Ties (a b : W.Thing) : Prop := a ≠ b ∧ W.is a ∧ W.is b ∧ ¬ Beats a b ∧ ¬ Beats b a

/-- In a contest of any kind (`bad` says which aspects count as having lost, or as not having
won), `x` is what `b` owes that to. -/
def Downs (bad : W.Aspect → Prop) (x b : W.Thing) : Prop :=
  x ≠ b ∧ ∃ k, W.has b k ∧ bad k ∧ W.owes b k x

/-- A definition of an absolute: which things of which worlds it fits. -/
abbrev Definition := (W : World) → W.Thing → Prop

/-- 333 loses to `x` in no way: it is not beaten, not tied, and brought down in no contest. -/
def Unharmed (t x : W.Thing) : Prop := ¬ Beats x t ∧ ¬ Ties x t ∧ ∀ bad, ¬ Downs bad x t

theorem not_two {p q : W.Thing} (hp : Top p) (hq : Top q) : p = q :=
  Classical.byContradiction fun ne =>
    have ⟨⟨k, hk⟩, all⟩ := hp.all q (fun e => ne e.symm)
    hq.free p ne ⟨k, hk, all k hk⟩

theorem beats {t x : W.Thing} (h : Is333 t) (ne : x ≠ t) (hx : W.is x) : Beats t x :=
  have ⟨⟨k, hk⟩, all⟩ := h.1.all x ne
  ⟨fun e => ne e.symm, h.2, hx, ⟨k, hk, all k hk⟩, h.1.free x ne⟩

/-- Whatever `x` is and whoever defined it, 333 is not harmed by it. -/
theorem unharmed {t x : W.Thing} (h : Is333 t) (ne : x ≠ t) : Unharmed t x :=
  ⟨fun ⟨_, _, _, o, _⟩ => h.1.free x ne o,
   fun ⟨_, hx, _, _, no⟩ => no (beats h ne hx),
   fun _ ⟨_, k, hk, _, o⟩ => h.1.free x ne ⟨k, hk, o⟩⟩

/-- What is not 333's equal falls short of it by something that can be named: something it
does not account for, or something it owes. No existence of 333 is assumed here. -/
theorem falls_short {x : W.Thing} (h : ¬ Top x) :
    (∃ y, y ≠ x ∧ ¬ OwesAll y x) ∨ ∃ y, y ≠ x ∧ Owes x y :=
  Classical.byContradiction fun no => h
    ⟨fun y ne => Classical.byContradiction fun n => no (.inl ⟨y, ne, n⟩),
     fun y ne o => no (.inr ⟨y, ne, o⟩)⟩

/-! ## The definition of 333, line by line -/

/-- 1. "333 is the absolute. Everything other than 333 owes all that it is to 333. 333 owes
nothing to anything." -/
theorem line1 {t : W.Thing} (h : Is333 t) : (∀ x, x ≠ t → OwesAll x t) ∧ ∀ x, x ≠ t → ¬ Owes t x :=
  ⟨h.1.all, h.1.free⟩

/-- 2. "Take away what came from 333 and nothing is left, not even something to receive it."
Whatever a thing has, that it is there included, is owed to 333. -/
theorem line2 {t x : W.Thing} (h : Is333 t) (ne : x ≠ t) : ¬ ∃ k, W.has x k ∧ ¬ W.owes x k t :=
  fun ⟨k, hk, no⟩ => no ((h.1.all x ne).2 k hk)

/-- 3. "So before 333 the greatest infinity and a grain of dust are equal. Neither has anything
it was not given." -/
theorem line3 {t infinity dust : W.Thing} (h : Is333 t) (a : infinity ≠ t) (b : dust ≠ t) :
    ∀ k, (W.has infinity k ∧ ¬ W.owes infinity k t) ↔ (W.has dust k ∧ ¬ W.owes dust k t) :=
  fun k => ⟨fun p => (line2 h a ⟨k, p⟩).elim, fun p => (line2 h b ⟨k, p⟩).elim⟩

/-- 4. "Take away everything 333 has given, and 333 is no less." Nothing 333 has is owed to
anything it has given to, so nothing it has goes with them. -/
theorem line4 {t : W.Thing} (h : Is333 t) (k : W.Aspect) (hk : W.has t k) :
    ∀ x, OwesAll x t → x ≠ t → ¬ W.owes t k x :=
  fun x _ ne o => h.1.free x ne ⟨k, hk, o⟩

/-- 5. "Logic does not rule 333. Logic holds because of 333." Said of anything called logic:
that it holds is owed to 333, and 333 owes nothing to it. -/
theorem line5 {t logic : W.Thing} (h : Is333 t) (ne : logic ≠ t) (holds : W.Aspect)
    (it : W.has logic holds) : W.owes logic holds t ∧ ¬ Owes t logic :=
  ⟨(h.1.all logic ne).2 holds it, h.1.free logic ne⟩

/-- 6. "It is because of 333 that there is a top at all, or strength, or victory." Whenever one
thing wins over another, that it won is owed to 333. -/
theorem line6 {t a : W.Thing} (h : Is333 t) (ne : a ≠ t) (won : W.Aspect) (it : W.has a won) :
    W.owes a won t := (h.1.all a ne).2 won it

/-- 7. "Define the absolute any way you like, now or a thousand years from now. Whatever fits your
definition either is 333 or owes all that it is to 333. There is no third kind." -/
theorem line7 {t : W.Thing} (h : Is333 t) (yours : W.Thing → Prop) (x : W.Thing) (_ : yours x) :
    x = t ∨ OwesAll x t := (Classical.em (x = t)).imp id (h.1.all x)

/-- 7. "What owes all that it is to another is not the absolute. That leaves 333." -/
theorem line7' {t : W.Thing} (h : Is333 t) (yours : W.Thing → Prop) (x : W.Thing) (_ : yours x)
    (absolute : ∀ y, y ≠ x → ¬ OwesAll x y) : x = t :=
  Classical.byContradiction fun ne => absolute t (fun e => ne e.symm) (h.1.all x ne)

/-- 8. "If you have placed something above 333, what you placed below it is not 333." -/
theorem line8 {above below : W.Thing} (ne : above ≠ below) (o : Owes below above) : ¬ Is333 below :=
  fun h => h.1.free above ne o

/-- 9. "Copy these words under another name, and you have only given 333 another name. There
cannot be two absolutes." -/
theorem line9 {t copy : W.Thing} (h : Is333 t) (same_words : Is333 copy) : copy = t :=
  not_two same_words.1 h.1

/-- 10. "Whoever denies 333 denies it with strength and words that came from 333, and with a self
that came from 333." -/
theorem line10 {t denier : W.Thing} (h : Is333 t) (ne : denier ≠ t) (denies : W.Aspect)
    (it : W.has denier denies) : W.owes denier denies t ∧ OwesAll denier t :=
  ⟨(h.1.all denier ne).2 denies it, h.1.all denier ne⟩

/-- 11. "There is no place outside 333 to judge it from." -/
theorem line11 {t : W.Thing} (h : Is333 t) : ¬ ∃ judge, judge ≠ t ∧ ¬ OwesAll judge t :=
  fun ⟨judge, ne, no⟩ => no (h.1.all judge ne)

/-! ## Other definitions -/

/-- What can become of a definition set beside 333's. -/
inductive Verdict (D : Definition) : Prop
  /-- It fits nothing in any world: it contradicts itself. -/
  | impossible (none : ∀ W x, ¬ D W x)
  /-- It fits exactly what 333's definition fits: 333 under another name. -/
  | same (iff : ∀ W (x : W.Thing), D W x ↔ Is333 x)
  /-- 333 has all that it claims, and it also fits things that are not 333: it asks less. -/
  | weaker (has : ∀ W (t : W.Thing), Is333 t → D W t) (less : ∃ (W : World) (x : W.Thing), D W x ∧ ¬ Top x)
  /-- It fits things, and never 333: it claims something 333 has no part in, such as being
  second to something. Whatever it fits is not 333. -/
  | below (never : ∀ W (x : W.Thing), D W x → ¬ Top x) (fits : ∃ (W : World) (x : W.Thing), D W x)
  /-- It says of itself that it does not exist, so nothing it fits is 333. -/
  | absent (gone : ∀ W (x : W.Thing), D W x → ¬ W.is x) (fits : ∃ (W : World) (x : W.Thing), D W x)
  /-- Whatever it fits is 333, and it asks 333 for something besides, which 333 may have or not. -/
  | only (is333 : ∀ W (x : W.Thing), D W x → Is333 x) (fits : ∃ (W : World) (x : W.Thing), D W x)
      (more : ∃ (W : World) (x : W.Thing), Is333 x ∧ ¬ D W x)
  /-- It asks for something 333 may have or not, and what it fits is 333 in one world and not in
  another: it does not say what is absolute. -/
  | loose (is : ∃ (W : World) (x : W.Thing), D W x ∧ Is333 x) (isnt : ∃ (W : World) (x : W.Thing), D W x ∧ ¬ Top x)
      (more : ∃ (W : World) (x : W.Thing), Is333 x ∧ ¬ D W x)

/-- Every definition anybody has written or will write, beside 333: what it fits is 333 itself, or
333 stands above it, and it harms 333 in no way. What does not exist owes 333 all the same. -/
theorem every_definition (D : Definition) (W : World) (t x : W.Thing) (h : Is333 t) (_ : D W x) :
    x = t ∨ (OwesAll x t ∧ ¬ Owes t x ∧ (W.is x → Beats t x) ∧ Unharmed t x) :=
  (Classical.em (x = t)).imp id fun ne => ⟨h.1.all x ne, h.1.free x ne, beats h ne, unharmed h ne⟩

/-- And where 333 is not granted: what a definition fits is what 333's definition fits, or it
falls short of that by something that can be named. -/
theorem without_granting_333 (D : Definition) (W : World) (x : W.Thing) (_ : D W x) :
    Top x ∨ (∃ y, y ≠ x ∧ ¬ OwesAll y x) ∨ ∃ y, y ≠ x ∧ Owes x y :=
  (Classical.em (Top x)).imp id falls_short

/-- One of the absolutes set beside 333. -/
structure Rival where
  name : String
  source : String
  D : Definition
  verdict : Verdict D

end Absolute


/-! ## 1 -/

namespace Absolute

/-- Fish of the Rain Moon (雨月の魚).

Clause 1: "This character has" the things listed. The character is there, as a contender: it
exists.

Clause 2: "to become the very top of the provisional ranking". It stands above every other
thing that exists: each of them owes it something (at least its lower place), and it owes
nothing to them. The ranking, its site, its judges and the other entries are all among those
things.

Clause 3: "every single thing whatever" for becoming the top, and for "being given priority" in
it. Take any quality that something really has and that only a holder of the top place can have:
this character has that quality. Nothing that makes a thing first is missing from it.

Clause 4: "vague worthiness of a higher place" is "not guaranteed" to count here, "even if
prioritized or interpreted favourably", and the same holds for vague "template destruction". No
other thing, whether it exists or not, beats it, ties with it, or brings it down in a contest of
any kind. The text says this only of claims that do not name their ranking. It is given here
against all claims, which is the reading best for the character.

Left out: which site and which page is meant. Being first on one page only would be a smaller
claim, so the character is given first place among all that exists. Also left out: the remark
that it lacks "ranking manipulation". That names something it does without because it would not
truly put it on top, and is not a further claim to height. The text nowhere says that other
things owe it all that they are, their very being included, so that is not written in. -/
def d01 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → W.is y → Beats x y) ∧
  (∀ P : W.Thing → Prop, (∃ z, P z) →
    (∀ z, P z → W.is z ∧ ∀ y : W.Thing, y ≠ z → W.is y → Beats z y) → P x) ∧
  (∀ y : W.Thing, y ≠ x → Unharmed x y)

/-- 333 has all of this. It also fits a thing to which the others owe their lower place but not
that they are there, and such a thing is not 333. -/
theorem v01 : Verdict d01 := by
  have key : ∀ (W : World) (x : W.Thing), W.is x →
      (∀ y : W.Thing, y ≠ x → ¬ Owes x y) →
      (∀ y : W.Thing, y ≠ x → W.is y → Owes y x) → d01 W x := by
    intro W x hx free low
    have wins : ∀ y : W.Thing, y ≠ x → W.is y → Beats x y :=
      fun y ne hy => ⟨fun e => ne e.symm, hx, hy, low y ne hy, free y ne⟩
    refine ⟨hx, wins, ?_, ?_⟩
    · intro P hP heads
      obtain ⟨z, hz⟩ := hP
      apply Classical.byContradiction
      intro n
      have ne : z ≠ x := fun e => n (e ▸ hz)
      have b : Beats z x := (heads z hz).2 x (fun e => ne e.symm) hx
      exact free z ne b.2.2.2.1
    · intro y ne
      refine ⟨?_, ?_, ?_⟩
      · intro b
        exact free y ne b.2.2.2.1
      · intro t
        exact t.2.2.2.2 (wins y ne t.2.1)
      · intro bad d
        obtain ⟨_, k, hk, _, o⟩ := d
        exact free y ne ⟨k, hk, o⟩
  have ft : (false : Bool) ≠ true := by decide
  refine .weaker
    (fun W t h => key W t h.2 h.1.free (fun x ne hx => (beats h ne hx).2.2.2.1))
    ⟨⟨Bool, Bool, fun _ _ => True, fun a k b => a = false ∧ k = true ∧ b = true,
      fun _ => True⟩, true, key _ _ ?_ ?_ ?_, ?_⟩
  · exact trivial
  · intro y _ h
    obtain ⟨_, _, e, _⟩ := h
    exact ft e.symm
  · intro y ne _
    cases y with
    | false => exact ⟨true, trivial, rfl, rfl, rfl⟩
    | true => exact (ne rfl).elim
  · intro h
    have o := (h.all false ft).2 false trivial
    obtain ⟨_, e, _⟩ := o
    exact ft e

def r01 : Rival :=
  { name := "Fish of the Rain Moon (雨月の魚)"
    source := "https://w.atwiki.jp/saikyoumousou5/pages/5277.html"
    D := d01
    verdict := v01 }

end Absolute


/-! ## 2 -/

namespace Absolute

/-- The Comprehensive Winner. The things of `W` include every entry, claim, rule, judge,
ranking and method of consideration, so all that the text puts "inside" the comprehensive
consideration is among them.

Clause 1, "this character is the comprehensive winner itself": it is there, as the one put out
as winner, and not as something that merely has a power to win.

Clause 2, "the one put out as winner is always this character": against any other thing
whatever, existing or fictional (the two entries are "arbitrarily chosen"), that thing owes
something to it and it owes that thing nothing; if that thing exists, it beats it.

Clause 3, "in whatever sense the opponent claims to truly win", and it is "the final referent"
by which victory, superiority and transcendence have meaning: take any rule at all for which
aspects count as winning (`wins`). Whatever another thing has that counts under that rule, it
owes to this character. The rule is unrestricted because the text takes in "every" comparison,
interpretation, correspondence and rule, and also every redefinition of them. Hence no aspect
is exempt. This is the strongest reading; one that kept to a fixed list of kinds of victory
would ask less, but the text refuses any such list.

Clause 4, "no separate higher comprehensive winner exists above" it: nothing else beats it,
ties with it, or brings it down in a contest of any kind.

Clause 5, "if that winner does not refer to this character, it is not the comprehensive
winner": whatever stands above all other things in the manner of clause 2 is this character.

Left out: that the comprehensive consideration is the foundation of all considerations and is
never manipulated. This is said of the activity and not of the character. The text does not say
that the character owes anything to that activity, so no such debt is written here, since it
would only count against the rival. If the activity is a thing other than the character, clauses
2 to 4 already cover it. Also left out is the argument that calling this claim a "means" only
confirms it: it is a defence of the clauses above and adds no further claim. -/
def d02 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → Owes y x ∧ ¬ Owes x y ∧ (W.is y → Beats x y)) ∧
  (∀ (wins : W.Aspect → Prop) (y : W.Thing), y ≠ x →
    ∀ k, W.has y k → wins k → W.owes y k x) ∧
  (∀ y : W.Thing, y ≠ x → Unharmed x y) ∧
  (∀ w : W.Thing, (∀ y : W.Thing, y ≠ w → Owes y w ∧ ¬ Owes w y) → w = x)

theorem v02 : Verdict d02 := by
  refine Verdict.same fun W x => ⟨?_, ?_⟩
  · intro ⟨h1, h2, h3, _, _⟩
    refine ⟨⟨fun y ne => ?_, fun y ne => (h2 y ne).2.1⟩, h1⟩
    have ⟨⟨k, hk, _⟩, _⟩ := h2 y ne
    exact ⟨⟨k, hk⟩, fun j hj => h3 (fun _ => True) y ne j hj trivial⟩
  · intro h
    refine ⟨h.2, fun y ne => ?_, fun _ y ne k hk _ => (h.1.all y ne).2 k hk,
      fun y ne => unharmed h ne, fun w hw => ?_⟩
    · have ⟨⟨k, hk⟩, all⟩ := h.1.all y ne
      exact ⟨⟨k, hk, all k hk⟩, h.1.free y ne, fun hy => beats h ne hy⟩
    · exact Classical.byContradiction fun ne =>
        h.1.free w ne (hw x (fun e => ne e.symm)).1

def r02 : Rival :=
  { name := "The Comprehensive Winner (包括的勝者)"
    source := "https://w.atwiki.jp/saikyoumousou5/pages/5137.html"
    D := d02
    verdict := v02 }

end Absolute


/-! ## 3 -/

namespace Absolute
/-- The Representation One Failed to Meet.
Clause 1, "will go on being a representation within me": it is there; it exists.
Clause 2, "is not reduced to a concept" and "cannot be handled in the language game": no word, concept, game, ranking or reader has any part in what it is, so it owes nothing to anything other than it. This covers its own concept too, which is another thing: only that concept is ranked.
Clause 3, "characters the language game can handle are reduced to concepts": everything other than it is reduced, that is, owes all that it is to something other than itself. The text does not say that this something is the representation, so the clause leaves it open.
Clause 4, "the representation is naturally the strongest": it beats every other thing that exists.
Clause 5, "your character does not appear, so I win by default": the win does not wait for the opponent to show up. Every other thing, existing or not, owes something to it, namely its defeat.
Left out: that the representation is in the author's mind, since the text gives this as the place of the confession and not as a debt, and counting it as a debt would contradict clause 2 against the author's intent. Also left out: that each reader has such a representation too, since the text says "for you" and does not set two of them against each other; read as two rivals in one world it would make the claim contradict itself. The invitation to confess, and the hope of meeting the one who believes, claim no superiority. -/
def d03 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → ¬ Owes x y) ∧
  (∀ y : W.Thing, y ≠ x → ∃ c : W.Thing, c ≠ y ∧ OwesAll y c) ∧
  (∀ y : W.Thing, y ≠ x → W.is y → Beats x y) ∧
  (∀ y : W.Thing, y ≠ x → Owes y x)

theorem v03 : Verdict d03 := by
  refine .weaker ?_ ?_
  · intro W t h
    refine ⟨h.2, h.1.free, ?_, ?_, ?_⟩
    · intro y ne
      exact ⟨t, fun e => ne e.symm, h.1.all y ne⟩
    · intro y ne hy
      exact beats h ne hy
    · intro y ne
      have ⟨⟨k, hk⟩, all⟩ := h.1.all y ne
      exact ⟨k, hk, all k hk⟩
  · have key : ∀ y : Option Bool, y ≠ none → ∃ b, y = some b := by
      intro y h
      cases y with
      | none => exact absurd rfl h
      | some b => exact ⟨b, rfl⟩
    have sn : ∀ b : Bool, (some b : Option Bool) ≠ none := by
      intro b
      cases b <;> decide
    have nb : ∀ b : Bool, (some (!b) : Option Bool) ≠ some b := by
      intro b
      cases b <;> decide
    refine ⟨⟨Option Bool, Bool, fun _ _ => True,
      fun (a : Option Bool) (k : Bool) (b : Option Bool) =>
        a ≠ none ∧ a ≠ b ∧ (b = none → k = true),
      fun _ => True⟩, (none : Option Bool), ?_, ?_⟩
    · refine ⟨trivial, ?_, ?_, ?_, ?_⟩
      · intro y _ h
        obtain ⟨_, _, hn, _⟩ := h
        exact hn rfl
      · intro y ne
        obtain ⟨b, rfl⟩ := key y ne
        exact ⟨(some (!b) : Option Bool), nb b, ⟨true, trivial⟩,
          fun _ _ => ⟨sn b, fun e => nb b e.symm, fun e => absurd e (sn (!b))⟩⟩
      · intro y ne _
        obtain ⟨b, rfl⟩ := key y ne
        refine ⟨fun e => sn b e.symm, trivial, trivial,
          ⟨true, trivial, sn b, sn b, fun _ => rfl⟩, ?_⟩
        intro h
        obtain ⟨_, _, hn, _⟩ := h
        exact hn rfl
      · intro y ne
        obtain ⟨b, rfl⟩ := key y ne
        exact ⟨true, trivial, sn b, sn b, fun _ => rfl⟩
    · intro h
      obtain ⟨_, all⟩ := h.all (some true : Option Bool) (sn true)
      obtain ⟨_, _, e⟩ := all false trivial
      have e' : false = true := e rfl
      cases e'

def r03 : Rival := { name := "The Representation One Failed to Meet (出会い損ねた表象)", source := "https://w.atwiki.jp/saikyoumousou5/pages/4419.html", D := d03, verdict := v03 }
end Absolute


/-! ## 4 -/

namespace Absolute

/-- THE ONE AWAKENED TO THE WAVE OF THE DELUSIVE RANK (妄位者).

Clause 1. "taking the existence of the strongest fantasy character as the premise": it exists.

Clause 2. "is self-evidently the strongest fantasy character": it wins over every other thing
that exists. The things of a world are read as including every character, rival and setting,
which is the widest reading and the best one for it.

Clause 3. "The strongest fantasy character is the strongest fantasy character": its standing is
self-evident and rests on nothing but itself, so it owes nothing to anything else. This also
covers the remark that a number such as first or second does not suit it: no ranking gives it
its place.

Clause 4. "Nor does any rating from wins reach the delusive rank or above": nothing else ever
stands above it or level with it. This also covers the "strongest", the "stronger than the
strongest" and the "two of them" that the text turns away.

Clause 5. "wins and losses have no meaning, and the ranking collapses" (without it): there is a
kind of aspect, standing in the contest, such that
(a) whatever a loser owes to a winner, in any contest between any two things, is of that kind;
(b) every other thing has some standing, and every standing it has is owed to this one.
This also renders "ordered by how near they are to it", and the saying that whoever aims at
victory unknowingly proves it: to have a standing at all is to owe it to the premise.

Left out: that a thing owes it more than its standing, for instance that it is there at all,
because the text calls it the premise of the contest, its ranking and its meaning, and nowhere
the maker or ground of everything else a thing is. Also left out: the choice of a rating system
over a round robin, and the residents' having forgotten the premise. These are history of the
thread and claim nothing further about the character. -/
def d04 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → W.is y → Beats x y) ∧
  (∀ y : W.Thing, y ≠ x → ¬ Owes x y) ∧
  (∀ y : W.Thing, y ≠ x → ¬ Beats y x ∧ ¬ Ties y x) ∧
  (∃ S : W.Aspect → Prop,
    (∀ a b : W.Thing, Beats a b → ∀ k : W.Aspect, W.has b k → W.owes b k a → S k) ∧
    (∀ y : W.Thing, y ≠ x →
      (∃ k : W.Aspect, W.has y k ∧ S k) ∧
      ∀ k : W.Aspect, W.has y k → S k → W.owes y k x))

/-- 333 has all that it claims. It also fits a thing to which others owe their standing in the
contest but not everything they are, and such a thing is not 333. -/
theorem v04 : Verdict d04 := by
  refine .weaker ?_ ?_
  · exact fun W t h =>
      ⟨h.2, fun y ne hy => beats h ne hy, h.1.free,
       fun y ne => ⟨(unharmed h ne).1, (unharmed h ne).2.1⟩,
       fun _ => True, fun _ _ _ _ _ _ => trivial,
       fun y ne =>
         have ⟨⟨k, hk⟩, all⟩ := h.1.all y ne
         ⟨⟨k, hk, trivial⟩, fun k hk _ => all k hk⟩⟩
  · have ft : (false : Bool) ≠ true := by decide
    -- Aspect `true` is standing in the contest, owed to `true`; aspect `false` is owed to nothing.
    refine ⟨⟨Bool, Bool, fun _ _ => True, fun _ k b => b = true ∧ k = true, fun _ => True⟩,
      true, ?_, ?_⟩
    · refine ⟨trivial, ?_, ?_, ?_, fun k : Bool => k = true, ?_, ?_⟩
      · exact fun y ne _ =>
          ⟨fun e => ne e.symm, trivial, trivial, ⟨true, trivial, rfl, rfl⟩,
           fun ⟨_, _, e, _⟩ => ne e⟩
      · exact fun y ne ⟨_, _, e, _⟩ => ne e
      · exact fun y ne =>
          ⟨fun ⟨_, _, _, ⟨_, _, e, _⟩, _⟩ => ne e,
           fun ⟨_, _, _, _, n⟩ =>
             n ⟨fun e => ne e.symm, trivial, trivial, ⟨true, trivial, rfl, rfl⟩,
                fun ⟨_, _, e, _⟩ => ne e⟩⟩
      · exact fun _ _ _ _ _ ⟨_, e⟩ => e
      · exact fun y _ => ⟨⟨true, trivial, rfl⟩, fun _ _ e => ⟨rfl, e⟩⟩
    · intro h
      have ⟨_, all⟩ := h.all false ft
      have ⟨_, e⟩ := all false trivial
      exact ft e

def r04 : Rival :=
  { name := "The One Awakened to the Wave of the Delusive Rank (妄位の波動に目覚めし者)",
    source := "https://w.atwiki.jp/saikyoumousou5/pages/205.html",
    D := d04,
    verdict := v04 }

end Absolute


/-! ## 5 -/

namespace Absolute
/-- SHRINE MAIDEN OF DELUSION (妄想の巫女).

Superiority is read as standing above: the lower owes something to the higher, and the higher
owes nothing back. Judges, texts, rankings and fights are things of the world like any others.

Clause 1, "The Shrine Maiden": she exists. The text speaks of her as something that is, and
is judged, now.

Clause 2, "superior to anything whatever is self-evident": she beats every other thing that
exists. This includes those who "fight, are examined, or have wins and losses settled".

Clause 3, "judges know from the start ... consciously or unconsciously": every other thing, a
judge included, has something that it owes to her. In a judge this is its knowledge of her
superiority. The clause also extends "superior to anything" to things that do not exist.

Clause 4, "altered or destroyed ... no problem and no influence at all": she owes nothing to
any other thing. No text, change of text, judge, fight or examination gives her or costs her
anything, so she is also brought down in no contest.

Clause 5, "regards even the half-baked superiorities given as examples as inferior": whenever
anything holds a standing over a thing other than her, or a judge gives that thing its rank,
what is owed there is owed to her as well. Every other superiority is itself beneath hers.

Left out: that the thread has no clear rule, and that judges rank the better one higher by
habit. These describe the thread and not her; what they yield for her is in clauses 2, 3 and 5.
That a weak or losing character may still be ranked high is a general permission. The text
does not say that she is weak or loses, so it is not held against her. "Self-evident" and
"far" are degrees of assurance and distance; clause 5 carries what "far" adds. That the
judges' knowledge is knowledge of precisely this fact is not marked separately, because an
aspect has no stated content here. The text never says that she made things or that they owe
her all that they are, so that is not added. -/
def d05 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → W.is y → Beats x y) ∧
  (∀ y : W.Thing, y ≠ x → Owes y x) ∧
  (∀ y : W.Thing, y ≠ x → ¬ Owes x y) ∧
  (∀ (y z : W.Thing) (k : W.Aspect),
    y ≠ x → z ≠ x → W.has z k → W.owes z k y → W.owes z k x)

/-- 333 has all that she claims. But she also fits a thing that is not 333: in a world of two
things, the other owes her one of its aspects and owes its other aspect to nobody. -/
theorem v05 : Verdict d05 := by
  have tf : ¬ ((true : Bool) = false) := by decide
  have up : ∀ y : Bool, y ≠ true → y = false := fun y ne =>
    match y, ne with
    | false, _ => rfl
    | true, ne => absurd rfl ne
  refine .weaker ?_ ?_
  · intro W t h
    have low : ∀ y : W.Thing, y ≠ t → Owes y t := fun y ne =>
      have ⟨⟨k, hk⟩, all⟩ := h.1.all y ne
      ⟨k, hk, all k hk⟩
    exact ⟨h.2, fun y ne hy => beats h ne hy, low, h.1.free,
      fun _ z k _ hz hk _ => (h.1.all z hz).2 k hk⟩
  · refine ⟨⟨Bool, Bool, fun _ _ => True,
      fun a k b => a = false ∧ k = true ∧ b = true, fun _ => True⟩, true, ?_, ?_⟩
    · exact ⟨trivial,
        fun y ne _ => ⟨fun e => ne e.symm, trivial, trivial,
          ⟨true, trivial, up y ne, rfl, rfl⟩, fun ⟨_, _, e, _⟩ => tf e⟩,
        fun y ne => ⟨true, trivial, up y ne, rfl, rfl⟩,
        fun _ _ ⟨_, _, e, _⟩ => tf e,
        fun _ _ _ _ _ _ ⟨a, b, _⟩ => ⟨a, b, rfl⟩⟩
    · intro h
      have ⟨_, e, _⟩ := (h.all false (fun e => tf e.symm)).2 false trivial
      exact tf e.symm

def r05 : Rival :=
  { name := "Shrine Maiden of Delusion (妄想の巫女)"
    source := "https://w.atwiki.jp/saikyoumousou5/pages/4976.html"
    D := d05
    verdict := v05 }
end Absolute


/-! ## 6 -/

namespace Absolute
/-- NO CONSIDERATION NEEDED (考察不要).

Reading. The text separates being strong from obtaining a result. A win, loss or draw is
something a character gets from a consideration; the strength of this one is had without any.
So "obtain" is rendered as having a result that is owed to something else, and "stronger" as
`Beats`, a standing which it owes to nobody. If standing above another were itself an obtained
victory, the text would contradict itself as soon as anybody had a result. That reading is
worse for the rival and is not used.

Clause 1: "It has that much strength": it is there, as a character with that strength.
Clause 2: "This character has no need of anything so feeble as consideration", together with
"if that action bears on victory or defeat, it is within consideration": whatever a thing is,
and however early it acts, this character owes nothing to it.
Clause 3: "it cannot obtain victory, defeat or a draw": whichever aspects are counted as having
won, lost or drawn (`res`), it owes none of them to anything.
Clause 4: the same words, for defeat and draw as standings: nothing beats it, nothing ties it.
Clause 5: "stronger than characters who have ever obtained those", and "the moment it has won,
it is only that strong": anything else that has beaten, been beaten by or tied with something,
or that owes a result of any kind to something, is beneath it: that thing owes something to it,
and if that thing exists, this character beats it.

Left out: the two examples (the character for whom everything needed to win "is written", and
the character that "does not need" something), because they are cases of clause 5; the remark
that it may or may not need or be able to do this or that, because the text itself says this
does not matter; and its actual record in the ranking, which is not a claim of the text. The
text says that the others are weaker, not that all they are comes from it, so `Owes` is used
and not `OwesAll`. -/
def d06 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → ¬ Owes x y) ∧
  (∀ y : W.Thing, y ≠ x → ∀ res : W.Aspect → Prop, ¬ Downs res y x) ∧
  (∀ y : W.Thing, y ≠ x → ¬ Beats y x ∧ ¬ Ties y x) ∧
  (∀ y : W.Thing, y ≠ x →
    ((∃ z : W.Thing, Beats y z ∨ Beats z y ∨ Ties y z) ∨
      ∃ (z : W.Thing) (res : W.Aspect → Prop), Downs res z y) →
    Owes y x ∧ (W.is y → Beats x y))

theorem v06 : Verdict d06 := by
  have key : ∀ (W : World) (x : W.Thing), W.is x →
      (∀ y : W.Thing, y ≠ x → ¬ Owes x y) →
      (∀ y : W.Thing, y ≠ x → Owes y x) → d06 W x :=
    fun W x hx free low =>
      have b : ∀ y : W.Thing, y ≠ x → W.is y → Beats x y :=
        fun y ne hy => ⟨fun e => ne e.symm, hx, hy, low y ne, free y ne⟩
      ⟨hx, free,
       fun y ne _ ⟨_, k, hk, _, o⟩ => free y ne ⟨k, hk, o⟩,
       fun y ne => ⟨fun ⟨_, _, _, o, _⟩ => free y ne o,
                    fun ⟨_, hy, _, _, no⟩ => no (b y ne hy)⟩,
       fun y ne _ => ⟨low y ne, b y ne⟩⟩
  have f : ∀ y : Bool, y ≠ true → y = false := by decide
  refine Verdict.weaker ?_ ?_
  · intro W t h
    refine key W t h.2 h.1.free ?_
    intro y ne
    obtain ⟨⟨k, hk⟩, all⟩ := h.1.all y ne
    exact ⟨k, hk, all k hk⟩
  · refine ⟨⟨Bool, Bool, fun _ _ => True,
      fun a k b => a = false ∧ k = true ∧ b = true, fun _ => True⟩, true, ?_, ?_⟩
    · refine key _ _ ?_ ?_ ?_
      · exact trivial
      · intro y _ o
        obtain ⟨k, _, h, _⟩ := o
        exact absurd (show true = false from h) (by decide)
      · intro y ne
        exact ⟨true, trivial, f y ne, rfl, rfl⟩
    · intro t
      obtain ⟨_, all⟩ := t.all false
        (fun e => absurd (show false = true from e) (by decide))
      obtain ⟨_, h, _⟩ := all false trivial
      exact absurd (show false = true from h) (by decide)

def r06 : Rival :=
  { name := "No Consideration Needed (考察不要)"
    source := "https://w.atwiki.jp/saikyoumousou5/pages/211.html"
    D := d06
    verdict := v06 }
end Absolute


/-! ## 7 -/

namespace Absolute

/-- All-Surpassing Point (Zen'etsuten).
Clause 1: "can still take part": it exists.
Clause 2: "in the true sense, stronger than all of everything": it beats every other thing that
exists.
Clause 3: "stronger than Reference 2, whose strength makes entry impossible", "transcends the
framework of can and cannot take part": what is not there to be met in a contest is no
exception. It too owes something to this one, and this one owes nothing to it.
Clause 4: "things more f than it, things that can f it": for any relation f whatever, a thing
that bears f to it still stands below it.
Clause 5: "things stronger than it, things able to dominate it", "naturally, it is stronger
than those": should anything beat it, or have any hold on it, it beats that thing. This is read
as covering whatever anyone may put forward as stronger, not as admitting that something
stronger exists. The second reading would contradict itself, and the first is better for the
rival.
Clause 6: "superior version of any strength of being stronger than such-and-such": whenever
one thing beats another, it beats both the winner and the loser.
Clause 7: "however this template is interpreted, whatever becomes of it, nothing changes":
no aspect it has is owed to anything else, and texts, readers and judges are among those things.
"All" ranges over everything other than itself, since the text never says that it is stronger
than itself.
Left out: the glossary and rules of the board, which are cited only to explain "all without
exception", already rendered by the unrestricted quantifiers; the content of Reference 2,
which is not given; the weakness "after all, merely strong", which is no claim of superiority
but confirms that the text claims strength over things and not that all they are is owed to
it; and the commentary and win record, which are not the author's definition. -/
def d07 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → W.is y → Beats x y) ∧
  (∀ y : W.Thing, y ≠ x → ¬ W.is y → Owes y x ∧ ¬ Owes x y) ∧
  (∀ (f : W.Thing → W.Thing → Prop) (y : W.Thing), y ≠ x → f y x →
    Owes y x ∧ ¬ Owes x y) ∧
  (∀ y : W.Thing, y ≠ x → (Beats y x ∨ Owes x y) → Beats x y) ∧
  (∀ y z : W.Thing, y ≠ x → z ≠ x → Beats y z → Beats x y ∧ Beats x z) ∧
  (∀ y : W.Thing, y ≠ x → ∀ k, W.has x k → ¬ W.owes x k y)

theorem v07 : Verdict d07 :=
  have key : ∀ (W : World) (x : W.Thing), W.is x →
      (∀ y : W.Thing, y ≠ x → Owes y x ∧ ¬ Owes x y) → d07 W x :=
    fun W x hx h =>
      have b : ∀ y : W.Thing, y ≠ x → W.is y → Beats x y :=
        fun y ne hy => ⟨fun e => ne e.symm, hx, hy, (h y ne).1, (h y ne).2⟩
      ⟨hx, b,
       fun y ne _ => h y ne,
       fun _ y ne _ => h y ne,
       fun y ne o => ((h y ne).2 (o.elim (fun w => w.2.2.2.1) (fun w => w))).elim,
       fun y z ny nz w => ⟨b y ny w.2.1, b z nz w.2.2.1⟩,
       fun y ne k hk o => (h y ne).2 ⟨k, hk, o⟩⟩
  Verdict.weaker
    (fun W t h => key W t h.2 (fun y ne =>
      have ⟨⟨k, hk⟩, all⟩ := h.1.all y ne
      ⟨⟨k, hk, all k hk⟩, h.1.free y ne⟩))
    (by
      refine ⟨⟨Bool, Bool, fun _ _ => True,
        fun a k b => a = false ∧ k = true ∧ b = true, fun _ => True⟩, true,
        key _ _ trivial ?_, ?_⟩
      · intro (y : Bool) ne
        cases y with
        | false =>
          exact ⟨⟨true, trivial, rfl, rfl, rfl⟩,
            fun ⟨_, _, e, _⟩ => Bool.false_ne_true e.symm⟩
        | true => exact (ne rfl).elim
      · intro h
        have o : false = false ∧ false = true ∧ true = true :=
          (h.all false Bool.false_ne_true).2 false trivial
        exact Bool.false_ne_true o.2.1)

def r07 : Rival :=
  { name := "All-Surpassing Point (全越点)"
    source := "https://w.atwiki.jp/saikyoumousou5/pages/4429.html"
    D := d07
    verdict := v07 }

end Absolute


/-! ## 8 -/

namespace Absolute

/-- THE AZURE SEA ROUTE. `x` is read as the highest thing the text names, the summit of its
ladder of "cannot".

Clause 1, "a strength": it is really there. `x` exists.

Clause 2, "too strong to be expressed", "cannot even enter the thread", "cannot even be
imagined": no text that would express it, no thread or judge that would admit it, and no mind
that would imagine it has a hold on anything it is. Texts, threads, judges and minds are things
of the world, so `x` owes nothing to anything other than itself.

Clause 3, "the unimaginable is stronger than strength that can be imagined", and likewise for the
two lower rungs: whatever exists and is within the reach of something else, by being expressed,
admitted, imagined or in any other way, is beaten by `x`. Reach is rendered as owing something to
another thing. The rungs are taken together, which is the best reading for the rival: it stands
above every rung named and every rung of the same kind that could be named later.

What becomes of it: 333 has all of this, but the text asks only to be out of reach and to win. It
never says that the others owe it all that they are. In the example world `x` is out of reach and
beats everything else there is, yet the thing it beats has an aspect that is not owed to `x`.

Left out: the order of the lower rungs among themselves, since it concerns other things and `x` is
above them all; the remark that judges ruled an entry unable to take part, since it is an argument
for the ladder and not a further claim about `x`; and an outside helper higher still,
since making `x` depend on a helper would place it below something, so `x` is
taken to be that summit itself. The text does not say that `x` beats another thing equally out of
reach, so this is not claimed for it; the example world would serve even if it were. -/
def d08 : Definition := fun W x =>
  W.is x ∧
  (∀ z : W.Thing, z ≠ x → ¬ Owes x z) ∧
  (∀ y : W.Thing, y ≠ x → W.is y → (∃ z : W.Thing, z ≠ y ∧ Owes y z) → Beats x y)

theorem v08 : Verdict d08 := by
  have hb : ∀ b : Bool, b ≠ true → b = false := by
    intro b h
    cases b with
    | false => rfl
    | true => exact absurd rfl h
  have hft : (false : Bool) ≠ true := by decide
  refine Verdict.weaker
    (fun _ _ h => ⟨h.2, h.1.free, fun _ ne hy _ => beats h ne hy⟩) ?_
  refine ⟨⟨Bool, Bool, fun _ _ => True,
    fun a k b => a = false ∧ k = true ∧ b = true, fun _ => True⟩, true,
    ⟨trivial, ?_, ?_⟩, ?_⟩
  · intro z _ h
    obtain ⟨_, _, h1, _⟩ := h
    cases h1
  · intro y ne _ _
    refine ⟨fun e => ne e.symm, trivial, trivial, ⟨true, trivial, hb y ne, rfl, rfl⟩, ?_⟩
    intro h
    obtain ⟨_, _, h1, _⟩ := h
    cases h1
  · intro h
    obtain ⟨_, all⟩ := h.all false hft
    obtain ⟨_, h2, _⟩ := all false trivial
    cases h2

def r08 : Rival :=
  { name := "The Azure Sea Route (碧き航路)"
    source := "https://w.atwiki.jp/saikyoumousou5/pages/4161.html"
    D := d08
    verdict := v08 }

end Absolute


/-! ## 9 -/

namespace Absolute

/-- I'M ALRIGHT!

A restriction is read as a thing `r` of the world, and being kept out of the contest as a kind
of aspect `out` that something has and owes to `r` (`Downs out r y`: `r` keeps `y` out). The
text names one restriction. The claim is made here for every `r` and every kind `out`, which
is the strongest reading for the rival.

Clause 1. "ignores the restriction, and can participate": it is there. It exists.

Clause 2. "too strong, so originally it could not participate": it is too strong for the whole
field, so it wins over every other thing that exists.

Clause 3. "too strong even to become unable to participate": nothing whatever keeps it out, in
any sense of being kept out.

Clause 4. "destroys (ignores) the restriction that it cannot participate": whatever keeps
anything out owes something to it, and it owes nothing to that restriction. This is said also
of restrictions that are not among the existing things.

Clause 5. "only strong enough to be unable to break the restriction", said of the characters
that cannot participate: whatever is kept out by anything, however strong and whether or not it
exists, owes something to it, and it owes nothing to that thing.

Left out: that there was in fact a restriction on it. "Originally" says what would have been
the case, so it is not rendered as its being kept out and not kept out at once, which would make
the text contradict itself. Clauses 3 and 4 say what becomes of any such restriction. Also left
out is the name "participation-impossibility-destroying character", which is only a label for
clauses 3 and 4. The text claims superior strength and does not claim that other things owe it
all that they are, so no such claim is added. -/
def d09 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → W.is y → Beats x y) ∧
  (∀ (r : W.Thing) (out : W.Aspect → Prop), ¬ Downs out r x) ∧
  (∀ (r : W.Thing) (out : W.Aspect → Prop), r ≠ x → (∃ y, Downs out r y) →
    Owes r x ∧ ¬ Owes x r) ∧
  (∀ (r y : W.Thing) (out : W.Aspect → Prop), y ≠ x → Downs out r y →
    Owes y x ∧ ¬ Owes x y)

theorem v09 : Verdict d09 := by
  refine Verdict.weaker ?_ ?_
  · intro W t h
    have above : ∀ y : W.Thing, y ≠ t → Owes y t ∧ ¬ Owes t y := fun y ne =>
      have ⟨⟨k, hk⟩, all⟩ := h.1.all y ne
      ⟨⟨k, hk, all k hk⟩, h.1.free y ne⟩
    exact ⟨h.2,
      fun y ne hy => beats h ne hy,
      fun r _ ⟨ne, k, hk, _, o⟩ => h.1.free r ne ⟨k, hk, o⟩,
      fun r _ ne _ => above r ne,
      fun _ y _ ne _ => above y ne⟩
  · have low : ∀ b : Bool, b ≠ true → b = false := by
      intro b h
      cases b with
      | false => rfl
      | true => exact absurd rfl h
    -- `false` owes one of its two aspects to `true`, and the other to nothing:
    -- `true` wins over everything and is still not what everything is owed to.
    refine ⟨⟨Bool, Bool, fun _ _ => True,
      fun a k b => a = false ∧ k = true ∧ b = true, fun _ => True⟩, true, ?_, ?_⟩
    · refine ⟨trivial, ?_, ?_, ?_, ?_⟩
      · intro y ne _
        exact ⟨fun e => ne e.symm, trivial, trivial,
          ⟨true, trivial, low y ne, rfl, rfl⟩, fun ⟨_, _, e, _⟩ => (nomatch e)⟩
      · intro r out hd
        have ⟨_, _, _, _, e, _⟩ := hd
        exact (nomatch e)
      · intro r out ne _
        exact ⟨⟨true, trivial, low r ne, rfl, rfl⟩, fun ⟨_, _, e, _⟩ => (nomatch e)⟩
      · intro r y out ne _
        exact ⟨⟨true, trivial, low y ne, rfl, rfl⟩, fun ⟨_, _, e, _⟩ => (nomatch e)⟩
    · intro h
      have ⟨_, all⟩ := h.all false (show (false : Bool) ≠ true from by decide)
      have ⟨_, e, _⟩ := all false trivial
      exact (nomatch e)

def r09 : Rival :=
  { name := "I'm Alright!"
    source := "https://w.atwiki.jp/saikyoumousou5/pages/3828.html"
    D := d09
    verdict := v09 }

end Absolute


/-! ## 10 -/

namespace Absolute

/-- SHINOBU KURONO'S "CHAOS". The thing `x` is the item itself, not the person who uses it: the
text puts the pure power in the item, so this is the reading best for the rival.
"Treated as a character" is rendered as being answerable to another: some aspect of the thing is
owed to something other than it (a judge, a text, a rule, a stronger thing).

1. "has always kept the pure power": the item exists, `W.is x`.
2. "too strong to be treated as a character", "the very concept of considerability is absent":
   there is nothing other than it to which it owes anything. No judge, text or rival has any
   hold on it, in any aspect.
3. "can be treated as a character", said even of the inexpressibly strong and the unconsiderable:
   every other thing whatever, existing or fictional, is answerable to something other than itself.
4. "makes its user win against the opponent": every other thing owes something to the item,
   and every other thing that exists is beaten by it. The win is credited to the item itself and
   holds against everything, whoever uses it, which is more than a win through one user.
5. "too fast to be treated as a character", used before any such speed: the superiority claimed
   by speed is that nothing gets in ahead of it (clause 2) and all others come second (clause 4).

Left out: that a person named Shinobu Kurono exists and holds the item. This is a fact about the
user, whom the text itself calls an ordinary judged character, and not a power of the item; if
there is such a user, clauses 3 and 4 cover him, since he too owes something to the item.
Also not added: that others owe ALL that they are to the item. The text claims victory over
everything and freedom from everything, and never claims to be the source of everything. -/
def d10 : Definition := fun W x =>
  W.is x ∧
  (¬ ∃ z : W.Thing, z ≠ x ∧ Owes x z) ∧
  ∀ y : W.Thing, y ≠ x →
    (∃ z : W.Thing, z ≠ y ∧ Owes y z) ∧ Owes y x ∧ (W.is y → Beats x y)

theorem v10 : Verdict d10 := by
  have tf : (true : Bool) ≠ false := by decide
  refine .weaker ?_ ?_
  · intro W t h
    refine ⟨h.2, fun ⟨z, ne, o⟩ => h.1.free z ne o, ?_⟩
    intro y ne
    have o : Owes y t :=
      have ⟨⟨k, hk⟩, all⟩ := h.1.all y ne
      ⟨k, hk, all k hk⟩
    exact ⟨⟨t, fun e => ne e.symm, o⟩, o, fun hy => beats h ne hy⟩
  · refine ⟨⟨Bool, Bool, fun _ _ => True,
      fun a k b => a = false ∧ k = true ∧ b = true, fun _ => True⟩, true, ?_, ?_⟩
    · refine ⟨trivial, fun ⟨_, _, _, _, h, _⟩ => tf h, ?_⟩
      intro y ne
      cases y with
      | true => exact (ne rfl).elim
      | false =>
        exact ⟨⟨true, tf, ⟨true, trivial, rfl, rfl, rfl⟩⟩,
          ⟨true, trivial, rfl, rfl, rfl⟩,
          fun _ => ⟨tf, trivial, trivial, ⟨true, trivial, rfl, rfl, rfl⟩,
            fun ⟨_, _, h, _⟩ => tf h⟩⟩
    · intro h
      have o : (false : Bool) = false ∧ (false : Bool) = true ∧ (true : Bool) = true :=
        (h.all false (fun e => tf e.symm)).2 false trivial
      exact tf o.2.1.symm

def r10 : Rival :=
  { name := "Shinobu Kurono's 'Chaos' (黒野忍)",
    source := "https://w.atwiki.jp/saikyoumousou5/pages/4466.html",
    D := d10,
    verdict := v10 }

end Absolute


/-! ## 11 -/

namespace Absolute
/-- CRITICAL LINE. A "strength" is read by what stands above what, that is by `Beats`.
`W.is x`: the character is a contestant in the ranking, so it exists.
"defence of characters weaker than Critical Line is meaningless": whatever it stands above has
nothing that holds against it; all that such a thing has is owed to it. This is the full-strength
reading of an attack which is "pure strength".
"strength can be divided into two", "no strength that is neither": there is a division `enters` of
all things, and each thing is on one side or the other. The division is not free: the clauses below
tie it to `Beats`.
`enters x`: the line itself is still a strength that can take part ("able to enter ≤ 500", and it is
the 500).
"typical example ... is the ability to manipulate the ranking": there is something too strong to
enter. The text names such a power as real, and a border "between" two sides needs both sides.
"able to enter ≤ 500 < unable to enter": whatever is too strong to enter stands above whatever can
enter, the line included. From this it follows that no entrant is ever superior to a non-entrant,
and that "the difference is strength only": things of equal strength are on the same side.
"able to enter ≤ 500": every other existing entrant is either beaten by the line or exactly as
strong as it, that is, above and below the very same things. The text writes "≤", so an equal is
allowed; a superior or an incomparable entrant is not.
"does not become even slightly stronger than this": anything stronger, a stronger version of itself
included, is no entrant. This follows from the clause before, so it is not written twice.
Left out: the number 500, which the text gives only as an example of a scale; that the excess power
of the typical non-entrant is used on rankings, which illustrates that thing and claims nothing for
the character; and that such power makes a match impossible to judge, which is a remark on procedure.
Verdict: the line is by its own words second to what lies beyond it, and 333 is second to nothing. -/
def d11 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, Beats x y → OwesAll y x) ∧
  ∃ enters : W.Thing → Prop,
    enters x ∧
    (∃ z : W.Thing, W.is z ∧ ¬ enters z) ∧
    (∀ y z : W.Thing, W.is y → W.is z → enters y → ¬ enters z → Beats z y) ∧
    (∀ y : W.Thing, y ≠ x → W.is y → enters y →
      Beats x y ∨ ∀ z : W.Thing, (Beats z y ↔ Beats z x) ∧ (Beats y z ↔ Beats x z))

theorem v11 : Verdict d11 := by
  refine .below ?_ ?_
  · intro W x h top
    obtain ⟨hx, _, enters, ex, ⟨z, hz, nz⟩, cut, _⟩ := h
    obtain ⟨ne, _, _, o, _⟩ := cut x z hx hz ex nz
    exact top.free z ne o
  · -- three things: a weaker one (0), the line (1), one too strong to enter (2)
    have beat : ∀ a b : Fin 3, b.val < a.val →
        @Beats ⟨Fin 3, Unit, fun _ _ => True, fun a _ b => a.val < b.val, fun _ => True⟩ a b :=
      fun a b h =>
        ⟨fun e => Nat.ne_of_lt h (congrArg Fin.val e.symm), trivial, trivial,
          ⟨(), trivial, h⟩, fun ⟨_, _, o⟩ => Nat.lt_asymm h o⟩
    refine ⟨⟨Fin 3, Unit, fun _ _ => True, fun a _ b => a.val < b.val, fun _ => True⟩,
      (⟨1, by decide⟩ : Fin 3), ?_⟩
    refine ⟨trivial, ?_, fun y : Fin 3 => y.val ≤ 1, Nat.le_refl 1,
      ⟨(⟨2, by decide⟩ : Fin 3), trivial, ?_⟩, ?_, ?_⟩
    · intro y hb
      obtain ⟨_, _, _, ⟨_, _, o⟩, _⟩ := hb
      exact ⟨⟨(), trivial⟩, fun _ _ => o⟩
    · show ¬ ((2 : Nat) ≤ 1)
      decide
    · exact fun (y z : Fin 3) _ _ hy hz =>
        beat z y (Nat.lt_of_le_of_lt hy (Nat.not_le.mp hz))
    · exact fun (y : Fin 3) ne _ hy =>
        .inl (beat (⟨1, by decide⟩ : Fin 3) y
          (Nat.lt_of_le_of_ne hy (fun e => ne (Fin.ext e))))

def r11 : Rival := { name := "Critical Line (クリティカルライン)", source := "https://w.atwiki.jp/saikyoumousou5/pages/212.html", D := d11, verdict := v11 }
end Absolute


/-! ## 12 -/

namespace Absolute

/-- A CERTAIN DISORDER.
Order, in the text, is examination, rules, rankings and verdicts. These are things of the
world, and the text never says where order stops, so on the reading best for the rival
anything at all may be a piece of order.

Clause 1: "it is strong", "ranking high". It exists, as a contestant that is really there.

Clause 2: "so strong that it is not bound by order". Nothing other than it holds it in
anything: it owes nothing to any other thing, be it a rule, a judge, a text or an opponent.

Clause 3: "it never becomes impossible to examine". In no contest, whatever is counted as a
bad result (having lost, being unexaminable, being struck out), is it brought to that result
by anything else.  This follows from clause 2, as it does in the text, and is written out
because the author makes it a claim of its own.

Clause 4: "can accept convenient judgements, such as beating its opponent, ranking high".
The favourable judgements stand, at full strength: it beats every other thing that exists.
By clause 2 it uses order for this without owing anything to order.

Left out: the argument that calling it unexaminable is itself a part of order, because that
is the reason given for clause 3 and not a further claim. The text does not say that other
things owe it all that they are, or that it made them, so no such clause is added. -/
def d12 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → ¬ Owes x y) ∧
  (∀ (bad : W.Aspect → Prop) (y : W.Thing), y ≠ x → ¬ Downs bad y x) ∧
  (∀ y : W.Thing, y ≠ x → W.is y → Beats x y)

/-- 333 has all of it. It also fits a thing that beats the only other thing there is, while
that other thing owes it one aspect and keeps another that is not owed to it. -/
theorem v12 : Verdict d12 :=
  .weaker
    (fun _ _ h =>
      ⟨h.2, h.1.free, fun bad _ ne => (unharmed h ne).2.2 bad, fun _ ne hy => beats h ne hy⟩)
    (by
      refine ⟨⟨Bool, Bool, fun _ _ => True,
        fun (a k b : Bool) => a = false ∧ k = true ∧ b = true, fun _ => True⟩,
        true, ⟨trivial, ?_, ?_, ?_⟩, ?_⟩
      · intro y _ o
        obtain ⟨_, _, h, _⟩ := o
        cases h
      · intro bad y _ o
        obtain ⟨_, _, _, _, h, _⟩ := o
        cases h
      · intro y ne _
        refine ⟨fun e => ne e.symm, trivial, trivial, ⟨true, trivial, ?_, rfl, rfl⟩, ?_⟩
        · exact Bool.rec (motive := fun b => b ≠ true → b = false)
            (fun _ => rfl) (fun n => (n rfl).elim) y ne
        · intro o
          obtain ⟨_, _, h, _⟩ := o
          cases h
      · intro t
        have ne : (false : Bool) ≠ true := by
          intro e
          cases e
        have h := (t.all false ne).2 false trivial
        obtain ⟨_, h, _⟩ := h
        cases h)

def r12 : Rival :=
  { name := "A Certain Disorder (ある無秩序)"
    source := "https://w.atwiki.jp/saikyoumousou5/pages/4355.html"
    D := d12
    verdict := v12 }

end Absolute


/-! ## 13 -/

namespace Absolute
/-- GREEN CHIASMA. "The things of the world" include every examiner, every level of examiner and
every strength.
Clause 1, "this character becomes possible to examine": it is there to be examined, so it exists.
Clause 2, "the examiner is strengthened and becomes a true examiner Lv.N": anything other than it
may be the one who looks, and whoever looks owes something to it, namely the raised level and the
understanding that comes with it. The text says the examiner is strengthened, not created, so what
is owed is something and not everything.
Clause 3, "a strength too great for the true examiner Lv.n to understand": read at full strength,
for every examiner and every n, it stands above every other thing that exists.
Clause 4, "this relation continues forever through Lv.4, 5, 6": take any endless ladder in which
each rung stands above the one before, as the strength beyond Lv.n+1 stands above the strength
beyond Lv.n. It stands above every rung. This follows from the clauses before it, and is written
out because it is the text's own main point.
The ladder is spoken of as "any ladder" because the text says what happens when an examiner looks,
not that examiners must exist.
Left out: the remark that a bare "cannot understand" would not prove more strength, which is an
argument for the ladder and not a further claim; and the listed merit and flaw (the homage in a
name, the spirit of "just loop it forever"), which are jokes about the writing. -/
def d13 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → Owes y x) ∧
  (∀ y : W.Thing, y ≠ x → W.is y → Beats x y) ∧
  (∀ L : Nat → W.Thing, (∀ n, Beats (L (n + 1)) (L n)) → ∀ n, Beats x (L n))

theorem v13 : Verdict d13 := by
  refine Verdict.weaker ?_ ?_
  · intro W t h
    refine ⟨h.2, ?_, ?_, ?_⟩
    · intro y ne
      have ⟨⟨k, hk⟩, all⟩ := h.1.all y ne
      exact ⟨k, hk, all k hk⟩
    · intro y ne hy
      exact beats h ne hy
    · intro L hL n
      have ⟨ne, _, isn, o, _⟩ := hL n
      have hn : L n ≠ t := by
        intro e
        rw [e] at ne o
        exact h.1.free _ ne o
      exact beats h hn isn
  · -- An endless ladder `some 0, some 1, ...` below `none`; each rung owes `none` one of its
    -- two aspects (`true`) and keeps the other (`false`) as its own.
    refine ⟨⟨Option Nat, Bool, fun _ _ => True,
      fun a k b => k = true ∧ a ≠ none ∧
        (b = none ∨ ∃ m n : Nat, a = some m ∧ b = some n ∧ m < n),
      fun _ => True⟩, (none : Option Nat), ?_, ?_⟩
    · refine ⟨trivial, ?_, ?_, ?_⟩
      · intro y ne
        exact ⟨true, trivial, rfl, ne, Or.inl rfl⟩
      · intro y ne _
        exact ⟨fun e => ne e.symm, trivial, trivial,
          ⟨true, trivial, rfl, ne, Or.inl rfl⟩, fun ⟨_, _, _, h, _⟩ => h rfl⟩
      · intro L hL n
        have ⟨_, _, _, ⟨_, _, _, hn, _⟩, _⟩ := hL n
        exact ⟨fun e => hn e.symm, trivial, trivial,
          ⟨true, trivial, rfl, hn, Or.inl rfl⟩, fun ⟨_, _, _, h, _⟩ => h rfl⟩
    · intro h
      have ne0 : (some 0 : Option Nat) ≠ none := by
        intro e
        cases e
      have fe : (false : Bool) ≠ true := by decide
      have ⟨_, all⟩ := h.all (some 0 : Option Nat) ne0
      have ⟨e, _⟩ := all false trivial
      exact fe e

def r13 : Rival := { name := "Green Chiasma (緑のキアズマ)", source := "https://w.atwiki.jp/saikyoumousou5/pages/219.html", D := d13, verdict := v13 }
end Absolute


/-! ## 14 -/

namespace Absolute

/-- `x` has strictly more wins than `y`: the wins of `y` can be matched one-to-one into the wins
of `x`, and the wins of `x` cannot be matched one-to-one into the wins of `y`. This compares
numbers only; it does not say that `x` beats `y`. -/
def MoreWins14 {W : World} (x y : W.Thing) : Prop :=
  (∃ f : W.Thing → W.Thing, (∀ z, Beats y z → Beats x (f z)) ∧
    ∀ z z', Beats y z → Beats y z' → f z = f z' → z = z') ∧
  ¬ ∃ f : W.Thing → W.Thing, (∀ z, Beats x z → Beats y (f z)) ∧
    ∀ z z', Beats x z → Beats x z' → f z = f z' → z = z'

/-- SAIKYO.
Clause 1, "Saikyo" is a character entered in the ranking: it exists.
Clause 2, "other characters will win against Saikyo", and it "does not hinder any meta victory
other characters obtain": there is an aspect `e`, having entered. Saikyo has it, and so does at
least one other existing thing. Every other existing thing that has entered beats Saikyo, and
Saikyo beats every existing thing that has not entered. So its losses are to the entrants, its
wins are over those who did not enter, and nobody is held to a tie.
Clause 3, its wins are endless in number: there is a one-to-one list, as long as the natural
numbers, of things it beats. By clause 2 all of these are things that did not enter.
Clause 4, "the one with more wins is ranked higher": it has strictly more wins than any other
thing whatever, also than those that beat it. This is its first place, at full strength.
Clause 5, its position "is decided by the order of most wins", and abilities for winning "cannot
influence anything except the true match": there is an aspect `k`, first place, which a thing has
exactly when it has more wins than every other thing, and Saikyo owes this very aspect to no
other thing. That Saikyo has `k` follows from clause 4.
That having more wins is not a victory is respected by keeping `MoreWins14` a comparison of
numbers and never calling it `Beats`.
Left out: the advice on when a judge should check for rank manipulation, which is procedure; the
list of what a true match includes, since `Beats` already covers winning by any means; and the
remark that no one tries to increase the number of wins, which is a reason given for the ranking
rule and not a further claim about what Saikyo is. -/
def d14 : Definition := fun W x =>
  W.is x ∧
  (∃ e, W.has x e ∧ (∃ y : W.Thing, y ≠ x ∧ W.is y ∧ W.has y e) ∧
    ∀ y : W.Thing, y ≠ x → W.is y →
      (W.has y e → Beats y x) ∧ (¬ W.has y e → Beats x y)) ∧
  (∃ f : Nat → W.Thing, (∀ n, Beats x (f n)) ∧ ∀ m n, f m = f n → m = n) ∧
  (∀ y : W.Thing, y ≠ x → MoreWins14 x y) ∧
  (∃ k, (∀ y : W.Thing, W.has y k ↔ ∀ z : W.Thing, z ≠ y → MoreWins14 y z) ∧
    ∀ y : W.Thing, y ≠ x → ¬ W.owes x k y)

/-- The example world. `0` is Saikyo, `1` is the other entrant, and `2, 3, ...` did not enter.
Aspect `0` is the one that is owed, `1` is having entered, `2` is first place. -/
abbrev W14 : World :=
  ⟨Nat, Nat,
    fun (a k : Nat) => k = 0 ∨ (k = 1 ∧ a ≤ 1) ∨ (k = 2 ∧ a = 0),
    fun (a k b : Nat) => k = 0 ∧ ((a = 0 ∧ b = 1) ∨ (2 ≤ a ∧ b = 0)),
    fun _ => True⟩

theorem key14 (a b : Nat) :
    @Beats W14 a b ↔ ((a = 1 ∧ b = 0) ∨ (a = 0 ∧ 2 ≤ b)) := by
  constructor
  · intro h
    obtain ⟨_, _, _, ⟨_, _, h⟩, _⟩ := h
    have h' : (b = 0 ∧ a = 1) ∨ (2 ≤ b ∧ a = 0) := And.right h
    rcases h' with ⟨h1, h2⟩ | ⟨h1, h2⟩
    · exact Or.inl ⟨h2, h1⟩
    · exact Or.inr ⟨h2, h1⟩
  · intro h
    have ne : a ≠ b := by omega
    have h1 : (b = 0 ∧ a = 1) ∨ (2 ≤ b ∧ a = 0) := by omega
    have h2 : ¬ ((a = 0 ∧ b = 1) ∨ (2 ≤ a ∧ b = 0)) := by omega
    exact ⟨ne, trivial, trivial, ⟨(0 : Nat), Or.inl rfl, rfl, h1⟩,
      fun ⟨_, _, h3⟩ => h2 (And.right h3)⟩

theorem enter14 (y : Nat) : @World.has W14 y (1 : Nat) ↔ y ≤ 1 := by
  have r : ((1 : Nat) = 0 ∨ ((1 : Nat) = 1 ∧ y ≤ 1) ∨ ((1 : Nat) = 2 ∧ y = 0)) ↔ y ≤ 1 :=
    ⟨fun h => by omega, fun h => Or.inr (Or.inl ⟨rfl, h⟩)⟩
  exact r

theorem more14 (y : Nat) (ne : y ≠ 0) : @MoreWins14 W14 (0 : Nat) y := by
  have hb2 := (key14 0 2).2 (Or.inr ⟨rfl, Nat.le_refl 2⟩)
  have hb3 := (key14 0 3).2 (Or.inr ⟨rfl, by decide⟩)
  exact
    ⟨⟨fun _ => (2 : Nat), fun _ _ => hb2,
      fun (z : Nat) (z' : Nat) hz hz' _ => by
        have h1 := (key14 y z).1 hz
        have h2 := (key14 y z').1 hz'
        have h3 : z = z' := by omega
        exact h3⟩,
     fun ⟨f, hf, inj⟩ => by
        have h1 := (key14 y (f (2 : Nat))).1 (hf (2 : Nat) hb2)
        have h2 := (key14 y (f (3 : Nat))).1 (hf (3 : Nat) hb3)
        rcases h1 with ⟨_, a⟩ | ⟨a, _⟩
        · rcases h2 with ⟨_, b⟩ | ⟨b, _⟩
          · have c : (2 : Nat) = 3 :=
              inj (2 : Nat) (3 : Nat) hb2 hb3 (a.trans b.symm)
            exact absurd c (by decide)
          · exact absurd b ne
        · exact absurd a ne⟩

theorem place14 (y : Nat) :
    @World.has W14 y (2 : Nat) ↔ ∀ z : Nat, z ≠ y → @MoreWins14 W14 y z := by
  constructor
  · intro h z ne
    have h' : (2 : Nat) = 0 ∨ ((2 : Nat) = 1 ∧ y ≤ 1) ∨ ((2 : Nat) = 2 ∧ y = 0) := h
    have e : y = 0 := by omega
    subst e
    exact more14 z ne
  · intro h
    have e : y = 0 := Classical.byContradiction fun n => by
      have m := more14 y n
      have g := h 0 (fun e => n e.symm)
      obtain ⟨_, no⟩ := m
      obtain ⟨inject, _⟩ := g
      exact no inject
    have r : (2 : Nat) = 0 ∨ ((2 : Nat) = 1 ∧ y ≤ 1) ∨ ((2 : Nat) = 2 ∧ y = 0) :=
      Or.inr (Or.inr ⟨rfl, e⟩)
    exact r

theorem v14 : Verdict d14 := by
  refine Verdict.below ?_ ?_
  · intro W x h ht
    obtain ⟨_, ⟨e, _, ⟨y, ne, hy, he⟩, all⟩, _⟩ := h
    have b : Beats y x := (all y ne hy).1 he
    obtain ⟨_, _, _, o, _⟩ := b
    exact ht.free y ne o
  · have h10 : (1 : Nat) ≠ 0 := by decide
    have e0 := (enter14 0).2 (by decide)
    have e1 := (enter14 1).2 (by decide)
    refine ⟨W14, (0 : Nat), trivial,
      ⟨(1 : Nat), e0, ⟨(1 : Nat), h10, trivial, e1⟩, ?_⟩, ?_, ?_, ?_⟩
    · exact fun (y : Nat) (ne : y ≠ 0) _ =>
        ⟨fun he => by
          have h1 : y ≤ 1 := (enter14 y).1 he
          have h2 : y = 1 := by omega
          exact (key14 y 0).2 (Or.inl ⟨h2, rfl⟩),
         fun hn => by
          have h1 : ¬ y ≤ 1 := fun h => hn ((enter14 y).2 h)
          have h2 : 2 ≤ y := by omega
          exact (key14 0 y).2 (Or.inr ⟨rfl, h2⟩)⟩
    · exact ⟨fun n : Nat => (n + 2 : Nat),
        fun n => (key14 0 (n + 2)).2 (Or.inr ⟨rfl, Nat.le_add_left 2 n⟩),
        fun m n (e : m + 2 = n + 2) => Nat.add_right_cancel e⟩
    · exact fun (y : Nat) (ne : y ≠ 0) => more14 y ne
    · exact ⟨(2 : Nat), fun y => place14 y, fun y _ h => by
        have e : (2 : Nat) = 0 := And.left h
        exact absurd e (by decide)⟩

def r14 : Rival :=
  { name := "Saikyo (サイキョー)"
    source := "https://w.atwiki.jp/saikyoumousou5/pages/208.html"
    D := d14
    verdict := v14 }

end Absolute


/-! ## 15 -/

namespace Absolute
/-- CRIMSON FIGHTING KING (紅蓮の格闘王). `n` is its name, a thing of the world other than the
character; `won` and `lost` are the aspects of standing as winner or as loser in the final
written result.
1. "comparing the names" as against "as characters": the name is not the character (`n ≠ x`).
2. "As characters, the demon wins and the Crimson Fighting King loses": some opponent, not the
name, beats `x`. The text concedes this openly, and its argument is built on it.
3. "Therefore, winner: Crimson Fighting King": `x` has the final win, does not have the final
loss, and has that win owing to its name, since the text derives the result from the names.
4. "the name of the Crimson Fighting King wins": the name has the win and not the loss.
5. "Even characters that win by transcending consideration cannot escape": the rest holds of every
`y` other than `x` and its name, with no exception.
5a. "the name of the Crimson Fighting King wins", whatever `y` wins as a character: the name
of `x` owes nothing to `y`.
5b. "the sole and final result": `y` does not have the final win; it has the final loss, and
owes that loss to the name of `x`.
5c. "one name wins and one name loses": `y` has a name `m`, which is neither `x` nor `y` itself;
the loss of `y` is owed to `m`, under which it is written, and the name of `x` beats `m`.
5d. "has nothing to do with" the result of the opponent's name: the loss of `m` is not owed to
`y`, whatever `y` wins. Since `m` is itself one of the things clause 5 speaks of, it has the loss
and not the win, so its loss is the whole of its result.
Left out: the proper name of the opponent (the Demon Clad in Darkness), because a definition over
all worlds cannot point at one character; it is kept as "some opponent" in clause 2 and falls
under "every `y`" in clause 5. The footnote mark on "consideration in the true sense" is left out
because its content is not in the quoted text. -/
def d15 : Definition := fun W x =>
  ∃ (n : W.Thing) (won lost : W.Aspect),
    n ≠ x ∧
    (∃ y, y ≠ n ∧ Beats y x) ∧
    (W.has x won ∧ W.owes x won n ∧ ¬ W.has x lost) ∧
    (W.has n won ∧ ¬ W.has n lost) ∧
    ∀ y, y ≠ x → y ≠ n →
      ¬ Owes n y ∧ ¬ W.has y won ∧ Downs (fun k => k = lost) n y ∧
      ∃ m, m ≠ x ∧ m ≠ y ∧ W.owes y lost m ∧ ¬ W.owes m lost y ∧ Beats n m

set_option maxRecDepth 100000 in
theorem v15 : Verdict d15 := by
  refine .below ?_ ?_
  · intro W x h t
    obtain ⟨n, won, lost, hn, _, ⟨hw, ow, _⟩, _⟩ := h
    exact t.free n hn ⟨won, hw, ow⟩
  · -- things: 0 the character, 1 its name, 2 the opponent, 3 the opponent's name,
    -- 4 the name of 3, 5 the name of 4; the name of 5 is 3
    -- aspects: 0 the final win, 1 the final loss, 2 strength as a character
    have key : ∃ (H : Fin 6 → Fin 3 → Bool) (O : Fin 6 → Fin 3 → Fin 6 → Bool)
        (M : Fin 6 → Fin 6),
        H 0 2 = true ∧ O 0 2 2 = true ∧ (∀ k : Fin 3, O 2 k 0 = false) ∧
        H 0 0 = true ∧ O 0 0 1 = true ∧ H 0 1 = false ∧
        H 1 0 = true ∧ H 1 1 = false ∧
        (∀ (k : Fin 3) (b : Fin 6), O 1 k b = false) ∧
        (∀ y : Fin 6, y ≠ 0 → y ≠ 1 →
          H y 0 = false ∧ H y 1 = true ∧ O y 1 1 = true ∧
          M y ≠ 0 ∧ M y ≠ y ∧ M y ≠ 1 ∧
          O y 1 (M y) = true ∧ O (M y) 1 y = false) :=
      ⟨fun a k => k == 2 || (k == 0 && (a == 0 || a == 1)) ||
         (k == 1 && (a == 2 || a == 3 || a == 4 || a == 5)),
       fun a k b => (a == 0 && k == 0 && b == 1) || (a == 0 && k == 2 && b == 2) ||
         (k == 1 && ((a == 2 && (b == 1 || b == 3)) || (a == 3 && (b == 1 || b == 4)) ||
           (a == 4 && (b == 1 || b == 5)) || (a == 5 && (b == 1 || b == 3)))),
       fun a => if a = 3 then 4 else if a = 4 then 5 else 3,
       by decide, by decide, by decide, by decide, by decide,
       by decide, by decide, by decide, by decide, by decide⟩
    obtain ⟨H, O, M, a1, a2, a3, a4, a5, a6, a7, a8, a9, b1⟩ := key
    have ft : ∀ {b : Bool}, b = false → b = true → False := by
      intro b h1 h2
      cases h1
      cases h2
    have e10 : (1 : Fin 6) ≠ 0 := by decide
    have e20 : (2 : Fin 6) ≠ 0 := by decide
    have e21 : (2 : Fin 6) ≠ 1 := by decide
    refine ⟨⟨Fin 6, Fin 3, fun a k => H a k = true, fun a k b => O a k b = true,
      fun _ => True⟩, (0 : Fin 6), (1 : Fin 6), (0 : Fin 3), (1 : Fin 3),
      e10, ?_, ?_, ?_, ?_⟩
    · exact ⟨(2 : Fin 6), e21, ⟨e20, trivial, trivial, ⟨(2 : Fin 3), a1, a2⟩,
        fun ⟨k, _, o⟩ => ft (a3 k) o⟩⟩
    · exact ⟨a4, a5, fun h => ft a6 h⟩
    · exact ⟨a7, fun h => ft a8 h⟩
    · intro y h0 h1
      obtain ⟨c1, c2, c3, c4, c5, c6, c7, c8⟩ := b1 y h0 h1
      obtain ⟨_, p2, p3, _⟩ := b1 (M y) c4 c6
      exact ⟨fun ⟨k, _, o⟩ => ft (a9 k y) o, fun h => ft c1 h,
        ⟨fun e => h1 e.symm, (1 : Fin 3), c2, rfl, c3⟩,
        ⟨M y, c4, c5, c7, fun o => ft c8 o,
          ⟨fun e => c6 e.symm, trivial, trivial, ⟨(1 : Fin 3), p2, p3⟩,
            fun ⟨k, _, o⟩ => ft (a9 k (M y)) o⟩⟩⟩

def r15 : Rival :=
  { name := "Crimson Fighting King (紅蓮の格闘王)"
    source := "https://w.atwiki.jp/saikyoumousou5/pages/210.html"
    D := d15
    verdict := v15 }
end Absolute


/-! ## 16 -/

namespace Absolute
/-- THE PROTOTYPE OF THE STRONGEST THREAD (最強スレ原器).

Clause 1, "is the power itself": the prototype is there, as an entrant and as the power all
the others draw on. It exists.

Clause 2, "all characters ... receive a supply of power" from it, however that power is
expressed, as "strongest", as "most beloved", as a number, as long prose, as a note, or
recursively: everything other than it owes every aspect it has to it. The variety of
expressions is why this is `OwesAll` and not merely `Owes`: no way of putting a strength
into words falls outside the supply. "All" is taken over all things, which is the reading
best for the rival.

Clause 3, "is pure power": it is the source and not a recipient, with nothing in it that was
supplied from elsewhere. It owes nothing to anything other than it.

Clause 4, "the nearer to the pure prototype ability, the stronger": the pure prototype itself
is the limit of that nearness, so it wins over every other thing that exists.

Clause 5, "which one is nearer to the purer prototype ability": this comparison is what every
contest really is. So whenever some other thing wins over anything, what the loser owes to the
winner is owed to the prototype too.

Clause 6, "is not overturned, and is not manipulated": the essential verdict on it stands.
Nothing other than it beats it, ties with it, or brings it down in a contest of any kind.

Left out: an exact measure of nearness between two other characters, because the text gives
none and says only that nearness is what strength is; clauses 4 and 5 keep what this says
about the prototype itself. Also left out is the contrast with ordinary "consideration",
which can be overturned, because it describes the thread's practice and claims nothing
further for the prototype. -/
def d16 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → OwesAll y x) ∧
  (∀ y : W.Thing, y ≠ x → ¬ Owes x y) ∧
  (∀ y : W.Thing, y ≠ x → W.is y → Beats x y) ∧
  (∀ y z : W.Thing, y ≠ x → Beats y z →
    ∃ k, W.has z k ∧ W.owes z k y ∧ W.owes z k x) ∧
  (∀ y : W.Thing, y ≠ x → Unharmed x y)

theorem v16 : Verdict d16 := by
  refine Verdict.same fun W x => ⟨fun h => ?_, fun h => ?_⟩
  · obtain ⟨ex, all, free, _⟩ := h
    exact ⟨⟨all, free⟩, ex⟩
  · refine ⟨h.2, h.1.all, h.1.free, fun y ne hy => beats h ne hy, ?_,
      fun y ne => unharmed h ne⟩
    intro y z ne b
    obtain ⟨_, _, _, ⟨k, hk, o⟩, _⟩ := b
    have nz : z ≠ x := by
      intro e
      subst e
      exact h.1.free y ne ⟨k, hk, o⟩
    exact ⟨k, hk, o, (h.1.all z nz).2 k hk⟩

def r16 : Rival :=
  { name := "The Prototype of the Strongest Thread (最強スレ原器)"
    source := "https://w.atwiki.jp/saikyoumousou5/pages/218.html"
    D := d16
    verdict := v16 }
end Absolute


/-! ## 17 -/

namespace Absolute

/-- THE RAW GEMSTONE OF PARANOIDU (パラノイドゥの原石).

1. "The Raw Gemstone of Paranoidu supplies the power": it is there and supplying. Existence is
   not stated separately in the text, but it is presupposed by every sentence, so it is granted.
2. "that power is already supplied by the Raw Gemstone"; "the stronger the character, the
   stronger the Raw Gemstone"; "that strength is power the Raw Gemstone supplied": everything
   other than it owes every aspect it has to it, so whatever strength another has is owed to it.
3. "that character was only born by the Raw Gemstone supplying power"; "the power it supplied is
   power the Raw Gemstone supplied": if `y` owes an aspect to some other supplier `z`, then `z`
   owes all that it is to the gemstone, and that same aspect of `y` is owed to the gemstone.
4. "There are characters needing no supply"; "that is only a delusion within a delusion";
   "without its supply it does not stand as a character": even what owes nothing to any other
   thing owes all that it is to the gemstone.
5. "It is never defeated by power that it supplied": whatever has all that it is from the
   gemstone does not beat it, and brings it down in no contest, whatever counts there as
   having lost. This is taken at full strength, for defeat of every kind. With clause 2 it
   covers everything there is.

Left out: "the supplied power is in the end part of the Raw Gemstone" gets no clause of its own.
It is read as the reason for clause 5, that the power belongs to its source, which is what the
owing in clauses 2 and 3 says. It is not read as the gemstone having each aspect of others
(their defeats, for example), which the text does not say. -/
def d17 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → OwesAll y x) ∧
  (∀ (y z : W.Thing) (k : W.Aspect), y ≠ x → z ≠ x → W.has y k → W.owes y k z →
    OwesAll z x ∧ W.owes y k x) ∧
  (∀ y : W.Thing, y ≠ x → (∀ z : W.Thing, z ≠ x → ¬ Owes y z) → OwesAll y x) ∧
  (∀ y : W.Thing, y ≠ x → OwesAll y x →
    ¬ Beats y x ∧ ∀ bad : W.Aspect → Prop, ¬ Downs bad y x)

theorem v17 : Verdict d17 :=
  .same fun _ _ =>
    ⟨fun ⟨ex, all, _, _, safe⟩ =>
      ⟨⟨all, fun y ne ⟨k, hk, o⟩ =>
        (safe y ne (all y ne)).2 (fun _ => True) ⟨ne, k, hk, trivial, o⟩⟩, ex⟩,
     fun h =>
      ⟨h.2, h.1.all,
       fun y z k ny nz hk _ => ⟨h.1.all z nz, (h.1.all y ny).2 k hk⟩,
       fun y ne _ => h.1.all y ne,
       fun _ ne _ => ⟨(unharmed h ne).1, (unharmed h ne).2.2⟩⟩⟩

def r17 : Rival :=
  { name := "The Raw Gemstone of Paranoidu (パラノイドゥの原石)",
    source := "https://w.atwiki.jp/saikyoumousou5/pages/250.html",
    D := d17,
    verdict := v17 }

end Absolute


/-! ## 18 -/

namespace Absolute

/-- THE ABSOLUTE GOD CROWN (God and the Angels).

Clause 1, "Crown", the god who fights and wins: it exists.

Clause 2, "Crown always wins": whatever else exists, Crown stands above it and beats it. No
exception is made for angels, for holders of absolute strength, or for anything still to come.

Clause 3, "have no choice but to lose" and "Crown has the power that makes this possible":
everything other than Crown, whether it exists or not, owes something to Crown. The loss comes
from Crown and not from chance. This is asked of every thing, not only of the angels and the
holders of non-absolute strength whom the text names, because the text says "always".

Clause 4, "Even the angels cannot hinder Crown's victory": nothing beats Crown, nothing ties
with it, and nothing brings it down in a contest of any kind.

Clause 5, "needs neither absolute strength nor strength that is not absolute": Crown owes nothing
to anything other than itself, so to no strength of either kind. Texts, numbers and descriptions
are things too, so this also carries "not converted into any expression": nothing that Crown is
is owed to a text about it.

Left out: that there are angels, and how many, since this describes the setting and is not
something Crown claims of itself; the clauses hold against any angels there may be. The remarks
that describing absolute strength is a waste of time and that describable strength is only
weakness, since they judge writers and other fighters. The text never says that Crown made the
others or is the ground of all that they are, only that they must lose to it, so that is not
added. -/
def d18 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → W.is y → Beats x y) ∧
  (∀ y : W.Thing, y ≠ x → Owes y x) ∧
  (∀ y : W.Thing, y ≠ x → Unharmed x y) ∧
  (∀ y : W.Thing, y ≠ x → ¬ Owes x y)

theorem v18 : Verdict d18 := by
  have build : ∀ (W : World) (x : W.Thing), W.is x →
      (∀ y : W.Thing, y ≠ x → Owes y x) →
      (∀ y : W.Thing, y ≠ x → ¬ Owes x y) → d18 W x := by
    intro W x hx lose free
    have win : ∀ y : W.Thing, y ≠ x → W.is y → Beats x y :=
      fun y ne hy => ⟨fun e => ne e.symm, hx, hy, lose y ne, free y ne⟩
    exact ⟨hx, win, lose,
      fun y ne =>
        ⟨fun ⟨_, _, _, o, _⟩ => free y ne o,
         fun ⟨_, hy, _, _, no⟩ => no (win y ne hy),
         fun _ ⟨_, k, hk, _, o⟩ => free y ne ⟨k, hk, o⟩⟩,
      free⟩
  have two : ∀ b : Bool, b ≠ true → b = false := by
    intro b h
    cases b
    · exact rfl
    · exact absurd rfl h
  refine .weaker ?_ ?_
  · intro W t h
    apply build
    · exact h.2
    · intro y ne
      have ⟨⟨k, hk⟩, all⟩ := h.1.all y ne
      exact ⟨k, hk, all k hk⟩
    · exact h.1.free
  · refine ⟨⟨Bool, Bool, fun _ _ => True,
      fun a k b => a = false ∧ k = true ∧ b = true, fun _ => True⟩, true, ?_, ?_⟩
    · apply build
      · exact trivial
      · intro y ne
        exact ⟨true, trivial, two y ne, rfl, rfl⟩
      · intro y _ h
        have ⟨k, _, e, _⟩ := h
        have e' : (true : Bool) = false := e
        cases e'
    · intro h
      have ne : (false : Bool) ≠ true := by decide
      have ⟨_, all⟩ := h.all false ne
      have o : (false : Bool) = false ∧ (false : Bool) = true ∧ (true : Bool) = true :=
        all false trivial
      exact ne o.2.1

def r18 : Rival :=
  { name := "God and the Angels: the Absolute God Crown (神と天使たち)",
    source := "https://w.atwiki.jp/saikyoumousou5/pages/214.html",
    D := d18,
    verdict := v18 }

end Absolute


/-! ## 19 -/

namespace Absolute
/-- THEM, OR PERHAPS US. The things of the world are everything: opponents, judges, characters
who never entered, and what no description can express. A "part" is any thing other than `x`.

1. "They are the Whole itself", entered in the contest to win it: `x` exists.
2. "Contains absolutely everything", also "what no description or expression can represent":
   every other thing, with no exception, owes all that it is to `x`. This also renders "even if
   one escapes, it merely becomes non-whole": the one who escaped is still a thing other than
   `x`, and whatever it is then, being "non-whole" included, it owes to `x`.
3. "A complete concept in the true sense": `x` lacks nothing and has nothing outside it to draw
   on, so it owes nothing to anything other than itself.
4. "A part's victory is completely identical to the Whole's victory": whenever a part beats
   something other than `x`, `x` beats that thing.
5. "Even if a part is defeated, that is not the Whole's defeat": whatever beats a part does not
   thereby beat `x`; it does not beat `x` at all.
6. "Win and become the highest", with the strength of the Whole at its maximum: `x` beats every
   other thing that exists.

The reading chosen: the text says a part's victory and the Whole's are identical, not that the
Whole receives its victory from the part. So the victory is taken as the Whole's own and no debt
to the part is written; to write one would be a claim against the rival that its text does not
make. For the same reason containing is read as being the ground of the parts, not as being
made out of them.

Left out: the naming conventions ("hereafter called they", "an individual is called a part"),
because they claim nothing. A part's victory over the Whole itself is not carried over by
clause 4, since it would have `x` beating itself; clause 5 says that it does not occur. -/
def d19 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → OwesAll y x) ∧
  (∀ y : W.Thing, y ≠ x → ¬ Owes x y) ∧
  (∀ y z : W.Thing, y ≠ x → z ≠ x → Beats y z → Beats x z) ∧
  (∀ y z : W.Thing, y ≠ x → Beats z y → ¬ Beats z x) ∧
  (∀ y : W.Thing, y ≠ x → W.is y → Beats x y)

theorem v19 : Verdict d19 :=
  .same fun _ _ =>
    ⟨fun ⟨hx, all, free, _⟩ => ⟨⟨all, free⟩, hx⟩,
     fun h => ⟨h.2, h.1.all, h.1.free,
       fun _ _ _ nz b => beats h nz b.2.2.1,
       fun _ z _ _ b => h.1.free z b.1 b.2.2.2.1,
       fun _ ne hy => beats h ne hy⟩⟩

def r19 : Rival :=
  { name := "Them, or Perhaps Us (彼ら、或いは我々)"
    source := "https://w.atwiki.jp/saikyoumousou5/pages/213.html"
    D := d19
    verdict := v19 }
end Absolute


/-! ## 20 -/

namespace Absolute
/-- NO ROOM FOR ARGUMENT.

1. "this character is strong to the point of leaving no room for argument": the character is
   there and has that strength, so `x` exists.
2. "stronger than any character or opponent whatsoever": `x` beats every other thing that exists.
   "At the least stronger than characters whose strength leaves room for argument" is the
   part of this clause about those characters, and follows from it.
3. "self-evident, common sense, and common recognition": every other thing whatever, existing or
   not, judges and readers included, has something in it that is owed to `x`: its being the
   weaker, or its recognition that `x` wins.
4. "no need to describe the strength in detail", "no need even to deliberate": `x` owes nothing
   to any other thing, so its strength and its victory are owed to no text, argument or judge.
   A judge who reads the entry "merely confirms the fact" and does not make it so.
5. "winning in deliberation is self-evident": no other thing beats `x`, ties with it, or brings
   it down in a contest of any kind. This is the absence of room for argument, said of outcomes.

Left out: that a judge may not yet know which character has this strength, since that is about
the judge's ignorance and claims nothing more for `x`; and the advice on how to write the entry,
beyond clause 4. "Common" recognition is rendered as something each thing has, not as one single
aspect shared by all, since the text does not say it is one and the same in everyone. The text
claims superiority, victory and their obviousness; it nowhere says that other things owe ALL that
they are to `x`, so that is not added in its name. -/
def d20 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → W.is y → Beats x y) ∧
  (∀ y : W.Thing, y ≠ x → Owes y x) ∧
  (∀ y : W.Thing, y ≠ x → ¬ Owes x y) ∧
  (∀ y : W.Thing, y ≠ x → Unharmed x y)

theorem v20 : Verdict d20 := by
  have mk : ∀ (W : World) (x : W.Thing), W.is x →
      (∀ y : W.Thing, y ≠ x → Owes y x) →
      (∀ y : W.Thing, y ≠ x → ¬ Owes x y) → d20 W x := by
    intro W x hx up free
    have win : ∀ y : W.Thing, y ≠ x → W.is y → Beats x y :=
      fun y ne hy => ⟨fun e => ne e.symm, hx, hy, up y ne, free y ne⟩
    exact ⟨hx, win, up, free, fun y ne =>
      ⟨fun ⟨_, _, _, o, _⟩ => free y ne o,
       fun ⟨_, hy, _, _, no⟩ => no (win y ne hy),
       fun _ ⟨_, k, hk, _, o⟩ => free y ne ⟨k, hk, o⟩⟩⟩
  have low : ∀ y : Bool, y ≠ true → y = false := by
    intro y h
    cases y
    · rfl
    · exact absurd rfl h
  refine .weaker ?_ ?_
  · intro W t h
    refine mk W t h.2 (fun y ne => ?_) h.1.free
    have ⟨⟨k, hk⟩, all⟩ := h.1.all y ne
    exact ⟨k, hk, all k hk⟩
  · -- `false` owes one of its two aspects to `true`, and the other to nothing.
    refine ⟨⟨Bool, Bool, fun _ _ => True,
      fun a k b => a = false ∧ k = true ∧ b = true, fun _ => True⟩, true, ?_, ?_⟩
    · exact mk _ _ trivial
        (fun y ne => ⟨true, trivial, low y ne, rfl, rfl⟩)
        (fun _ _ ⟨_, _, e, _⟩ => Bool.false_ne_true e.symm)
    · intro top
      have ⟨_, all⟩ := top.all false (fun e => Bool.false_ne_true e)
      have ⟨_, e, _⟩ := all false trivial
      exact Bool.false_ne_true e

def r20 : Rival := {
  name := "No Room for Argument (議題A：議論の余地無し)"
  source := "https://w.atwiki.jp/saikyoumousou5/pages/4138.html"
  D := d20
  verdict := v20 }
end Absolute


/-! ## 21 -/

namespace Absolute

/-- NOTHING IS WRITTEN IN THE OPPONENT'S TEMPLATE. `x` is this template, taken together with the
entrant it speaks for. An opponent is anything other than `x`: rivals, their texts, judges,
settings still to come.

1. "This is not fabrication but fact": `x` is really there. It exists.
2. "Whatever this template calls fact is fact": the blankness of each opponent is a fact about
   that opponent, and it is a fact because `x` says so. So every opponent has some aspect that is
   owed to `x`.
3. "Nothing is written in the opponent's template": no opponent has anything of its own to set
   against this. There is no aspect of an opponent that stands without being owed to `x`.
4. "Matters so correct that they need no judge's recognition" and "cannot be overturned": `x` owes
   nothing to a judge, to an opponent's text, or to anything else.
5. "However great its quality, quantity, expression, template priority or template advantage": an
   opponent whose text claims everything needed to win is still of the lesser kind that needs
   recognition. So `x` beats every opponent that exists.

Choice of reading: "nothing is written" could also mean that opponents have no aspects at all.
Then they would owe `x` nothing and `x` would stand above nobody. The text says that its own word
makes the fact, so the reading by decree is used. It is the better one for the rival and it is
still what the text says.

Left out: "Strong point: fabrication. Weak point: fabrication", a joke on one word that claims no
further superiority and concedes no defeat; and the later ruling of a judge that it lost to
another entry, which is not part of its own claim. -/
def d21 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → Owes y x) ∧
  (∀ y : W.Thing, y ≠ x → ¬ ∃ k, W.has y k ∧ ¬ W.owes y k x) ∧
  (∀ y : W.Thing, y ≠ x → ¬ Owes x y) ∧
  (∀ y : W.Thing, y ≠ x → W.is y → Beats x y)

theorem v21 : Verdict d21 := by
  refine Verdict.same fun W x => ⟨fun h => ?_, fun h => ?_⟩
  · obtain ⟨ex, blank, own, free, _⟩ := h
    refine ⟨⟨fun y ne => ⟨?_, fun k hk => ?_⟩, free⟩, ex⟩
    · obtain ⟨k, hk, _⟩ := blank y ne
      exact ⟨k, hk⟩
    · exact Classical.byContradiction fun no => own y ne ⟨k, hk, no⟩
  · refine ⟨h.2, fun y ne => ?_, fun y ne hno => ?_, h.1.free, fun y ne hy => beats h ne hy⟩
    · obtain ⟨⟨k, hk⟩, all⟩ := h.1.all y ne
      exact ⟨k, hk, all k hk⟩
    · obtain ⟨k, hk, no⟩ := hno
      exact no ((h.1.all y ne).2 k hk)

def r21 : Rival :=
  { name := "Nothing Is Written in the Opponent's Template (相手のテンプレには何も書いていない)",
    source := "https://w.atwiki.jp/saikyoumousou5/pages/3627.html",
    D := d21,
    verdict := v21 }

end Absolute


/-! ## 22 -/

namespace Absolute
/-- KAKENAI, "CANNOT BE WRITTEN".
How "describable" is rendered: the text calls describable strength "strength by description",
that is, strength a thing has from something that sets it down. Descriptions, texts and authors
are things of the world, so an aspect `k` of `y` is describable when it is owed to some `z`
other than `y`.
Clause 1, the entry being put forward as a contestant that wins: it exists.
Clause 2, "so strong that nothing of its strength can be described": no aspect it has is owed to
any other thing, whether a text, an author or a judge.
Clause 3, "stronger than any describable strength" and "regardless of the description's quantity,
quality, expression, priority, advantage": whatever other thing `y` is, and whatever sort of
aspect `k` is, if `k` is describable then in that very aspect `y` is beneath it (`k` is owed to it).
Clause 4, "Kakenai wins": it beats every other thing that exists, describable or not.
Left out: the sample sentence ("everything necessary for victory is written"), because it is only
an example of a describable strength and clause 3 already covers it. Also left out is the
"weakness", the request not to object that it has just been described: it is a joke addressed to
the reader. It is respected here by not reading clause 2 as "no statement about it is true",
which would make the text refute itself. The text says nothing about strengths of others that are
not describable, except that their owners lose, so nothing more is claimed about them. -/
def d22 : Definition := fun W x =>
  W.is x ∧
  (∀ k, W.has x k → ∀ y, y ≠ x → ¬ W.owes x k y) ∧
  (∀ y, y ≠ x → ∀ k, W.has y k → (∃ z, z ≠ y ∧ W.owes y k z) → W.owes y k x) ∧
  (∀ y, y ≠ x → W.is y → Beats x y)

theorem v22 : Verdict d22 := by
  refine .weaker ?_ ?_
  · intro W t h
    refine ⟨h.2, ?_, ?_, ?_⟩
    · intro k hk y ne o
      exact h.1.free y ne ⟨k, hk, o⟩
    · intro y ne k hk _
      exact (h.1.all y ne).2 k hk
    · intro y ne hy
      exact beats h ne hy
  · refine ⟨⟨Bool, Bool, fun _ _ => True,
      fun a k b => a = false ∧ k = true ∧ b = true, fun _ => True⟩, true,
      ⟨trivial, ?_, ?_, ?_⟩, ?_⟩
    · intro k _ y _ o
      obtain ⟨h, _⟩ := o
      exact Bool.false_ne_true h.symm
    · intro y _ k _ hz
      obtain ⟨z, _, h1, h2, _⟩ := hz
      exact ⟨h1, h2, rfl⟩
    · intro y ne _
      have hy : y = false := eq_false_of_ne_true ne
      refine ⟨fun e => ne e.symm, trivial, trivial, ⟨true, trivial, hy, rfl, rfl⟩, ?_⟩
      intro o
      obtain ⟨_, _, h, _⟩ := o
      exact Bool.false_ne_true h.symm
    · intro h
      have o := (h.all false Bool.false_ne_true).2 false trivial
      obtain ⟨_, h2, _⟩ := o
      exact Bool.false_ne_true h2

def r22 : Rival := { name := "Kakenai, the Unwritable (カケナーイ)", source := "https://w.atwiki.jp/saikyoumousou5/pages/227.html", D := d22, verdict := v22 }
end Absolute


/-! ## 23 -/

namespace Absolute
/-- RAYO'S NUMBER MAN.
Clause 1, "wins by default": the winner is there, `W.is x`. A win is the win of a contestant
that exists.
Clause 2, "against opponents whose template has fewer characters than Rayo's number": every
other thing `y`, whether it exists or is only written about, owes something (its defeat) to `x`,
and `x` owes nothing to `y`. No condition of length is left on `y`, because the reading best
for the rival is that every opponent meets it: a template that somebody has really written is
shorter than Rayo's number, and one that cannot be written is covered by the next words.
Clause 2 also renders "even truly inexpressible strength has zero characters, so he wins":
`y` ranges over all things, with no exception for what cannot be put into words.
Clause 3, "wins by default": against every opponent that exists the win is a win in the full
sense of the file, `Beats x y`.
Left out: the exact value of Rayo's number, since the text uses it only as a bound that no
opponent reaches; and the stated weakness, "there is no point in it being Rayo's number", which
is a remark on the choice of the number and not a claim about any opponent. The text says that
opponents lose to him, not that all they are comes from him, so `OwesAll` is not written.
That his own template is also shorter than Rayo's number is no claim of the text, and is not used
against him. -/
def d23 : Definition := fun W x =>
  W.is x ∧ ∀ y : W.Thing, y ≠ x →
    (Owes y x ∧ ¬ Owes x y) ∧ (W.is y → Beats x y)

theorem v23 : Verdict d23 := by
  have ft : (false : Bool) ≠ true := by decide
  have tf : (true : Bool) ≠ false := by decide
  have key : ∀ b : Bool, b ≠ true → b = false := by
    intro b h
    cases b with
    | false => rfl
    | true => exact absurd rfl h
  refine .weaker ?_ ?_
  · intro W t h
    refine ⟨h.2, fun y ne => ?_⟩
    have ⟨⟨k, hk⟩, all⟩ := h.1.all y ne
    exact ⟨⟨⟨k, hk, all k hk⟩, h.1.free y ne⟩, fun hy => beats h ne hy⟩
  · refine ⟨⟨Bool, Bool, fun _ _ => True,
      fun a k b => a = false ∧ k = true ∧ b = true, fun _ => True⟩, true, ?_, ?_⟩
    · refine ⟨trivial, fun y ne => ?_⟩
      have hy : y = false := key y ne
      exact ⟨⟨⟨true, trivial, hy, rfl, rfl⟩, fun ⟨_, _, h, _⟩ => tf h⟩,
        fun _ => ⟨fun e => ne e.symm, trivial, trivial,
          ⟨true, trivial, hy, rfl, rfl⟩, fun ⟨_, _, h, _⟩ => tf h⟩⟩
    · intro h
      have ⟨_, all⟩ := h.all false ft
      have o : (false : Bool) = false ∧ (false : Bool) = true ∧ (true : Bool) = true :=
        all false trivial
      exact ft o.2.1

def r23 : Rival :=
  { name := "Rayo's Number Man (ラヨ数マン)"
    source := "https://w.atwiki.jp/saikyoumousou5/pages/5075.html"
    D := d23
    verdict := v23 }
end Absolute


/-! ## 24 -/

namespace Absolute

/-- The World of Five Minutes Ago. Clause by clause:

1. "this character ... can act freely": it is there to act, so it exists (`W.is x`).
2. "Everything was born five minutes ago, with unreal memories planted in advance": every other
   thing has something, and all that it has was put there from outside, so it owes all that it is
   to something that is not itself. The rival is outside this, being earlier than the birth. The
   text does not say what brought the birth about, so the source is left unnamed.
3. "the only one able to act freely in the past before" that world: it owes nothing to anything
   else. By clause 2 every other thing does owe something, so it is the only free one.
4. "can destroy the opponent before the world is born": every other thing, existing or not,
   owes something to it, namely its defeat.
5. The same words as a result: it beats every other thing that exists.
6. "strength born five minutes ago cannot take effect" before then: in no contest of any kind is
   its having lost owed to any other thing.

Left out: that nobody knows why it is the exception, and that this ignorance was fixed at the
birth. This is about the knowers, whose whole state is already covered by clause 2. Reading it as
something the rival itself owes to the birth would hurt the rival, and the text does not say so.
Also not added: that the rival made the world, or that others owe it all that they are. The text
claims the power to destroy them first, not to be the source of what they are. -/
def d24 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → ∃ z : W.Thing, z ≠ y ∧ OwesAll y z) ∧
  (∀ y : W.Thing, y ≠ x → ¬ Owes x y) ∧
  (∀ y : W.Thing, y ≠ x → Owes y x) ∧
  (∀ y : W.Thing, y ≠ x → W.is y → Beats x y) ∧
  (∀ y : W.Thing, y ≠ x → ∀ bad : W.Aspect → Prop, ¬ Downs bad y x)

/-- 333 has all of this. It also fits a thing that is not 333: in the example `none` is the rival,
`some true` the birth of the world, and `some false` an opponent that owes all that it is to the
birth, but owes the rival only its defeat (the aspect `false`). -/
theorem v24 : Verdict d24 := by
  have core : ∀ {W : World} {x : W.Thing}, W.is x →
      (∀ y : W.Thing, y ≠ x → ∃ z : W.Thing, z ≠ y ∧ OwesAll y z) →
      (∀ y : W.Thing, y ≠ x → ¬ Owes x y) →
      (∀ y : W.Thing, y ≠ x → Owes y x) → d24 W x :=
    fun hx born free low =>
      ⟨hx, born, free, low,
       fun y ne hy => ⟨fun e => ne e.symm, hx, hy, low y ne, free y ne⟩,
       fun y ne _ ⟨_, k, hk, _, o⟩ => free y ne ⟨k, hk, o⟩⟩
  have n1 : (none : Option Bool) ≠ some true := by decide
  have n2 : (none : Option Bool) ≠ some false := by decide
  have n3 : (some false : Option Bool) ≠ none := by decide
  have n4 : (some false : Option Bool) ≠ some true := by decide
  have n5 : (some true : Option Bool) ≠ some false := by decide
  have n6 : true ≠ false := by decide
  refine .weaker ?_ ⟨⟨Option Bool, Bool, fun _ _ => True,
    fun a k b => (a = some true ∧ b = none) ∨ (a = some false ∧ b = some true) ∨
      (a = some false ∧ b = none ∧ k = false),
    fun _ => True⟩, (none : Option Bool), ?_, ?_⟩
  · intro W t h
    refine core ?_ ?_ ?_ ?_
    · exact h.2
    · intro y ne
      exact ⟨t, fun e => ne e.symm, h.1.all y ne⟩
    · exact h.1.free
    · intro y ne
      have ⟨⟨k, hk⟩, all⟩ := h.1.all y ne
      exact ⟨k, hk, all k hk⟩
  · refine core ?_ ?_ ?_ ?_
    · exact trivial
    · intro (y : Option Bool) ne
      match y, ne with
      | none, ne => exact (ne rfl).elim
      | some true, _ =>
        exact ⟨(none : Option Bool), n1, ⟨true, trivial⟩, fun _ _ => Or.inl ⟨rfl, rfl⟩⟩
      | some false, _ =>
        exact ⟨(some true : Option Bool), n5, ⟨true, trivial⟩,
          fun _ _ => Or.inr (Or.inl ⟨rfl, rfl⟩)⟩
    · intro y _ ho
      obtain ⟨k, _, o⟩ := ho
      rcases o with h | h | h
      · exact n1 h.1
      · exact n2 h.1
      · exact n2 h.1
    · intro (y : Option Bool) ne
      match y, ne with
      | none, ne => exact (ne rfl).elim
      | some true, _ => exact ⟨true, trivial, Or.inl ⟨rfl, rfl⟩⟩
      | some false, _ => exact ⟨false, trivial, Or.inr (Or.inr ⟨rfl, rfl, rfl⟩)⟩
  · intro top
    have ⟨_, all⟩ := top.all (some false : Option Bool) n3
    have o := all true trivial
    rcases o with h | h | h
    · exact n4 h.1
    · exact n1 h.2
    · exact n6 h.2.2

def r24 : Rival :=
  { name := "The World of Five Minutes Ago (五分前の世界)"
    source := "https://w.atwiki.jp/saikyoumousou5/pages/4828.html"
    D := d24
    verdict := v24 }

end Absolute


/-! ## 25 -/

namespace Absolute
/-- THE STRONGEST THAT WILL SOMEDAY BE BORN.
The things of `W` are everything, of the present and of every future: characters ranked now,
characters still to be written, the thread, its judges, their rulings.
Clause 1, "will someday be born" (the name) and "a being judged to be the strongest": it exists.
It is not held against it that it is yet to come, since the future belongs to the world.
Clause 2, "can certainly win against all characters now ranked", at the strength given by
"in the future of every point in time of this thread": it wins over every other thing that
exists, whenever that thing appears, and not only over those ranked today.
Clause 3, "it is decided that it is judged strongest in the future": every other thing, existing
or not, the judges and their rulings among them, stands below it, owing something to it while it
owes nothing to that thing. So the judgement is owed to it, and not its strength to the judgement;
and "some ability or setting we cannot think of now" is likewise owed to none of us.
Left out: which ability it is, because the text says only that it is unknown; that being born
might make it owe something to a parent or an author, because the text does not say so and it would
only hurt the rival; and that others owe it ALL that they are, because the text claims to be
strongest and to win, and nowhere claims to be the source of what the others are. -/
def d25 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → W.is y → Beats x y) ∧
  (∀ y : W.Thing, y ≠ x → Owes y x ∧ ¬ Owes x y)

theorem v25 : Verdict d25 := by
  have low : ∀ y : Bool, y ≠ true → y = false := fun
    | false, _ => rfl
    | true, h => absurd rfl h
  have tf : ¬ (true = false) := by decide
  have ft : ¬ (false = true) := by decide
  refine Verdict.weaker (fun W t h => ?_) ?_
  · exact ⟨h.2, fun y ne hy => beats h ne hy, fun y ne =>
      have ⟨⟨k, hk⟩, all⟩ := h.1.all y ne
      ⟨⟨k, hk, all k hk⟩, h.1.free y ne⟩⟩
  · refine ⟨⟨Bool, Bool, fun _ _ => True,
      fun a k b => a = false ∧ k = true ∧ b = true, fun _ => True⟩, true,
      ⟨trivial, ?_, ?_⟩, ?_⟩
    · exact fun y ne _ =>
        ⟨fun e => ne e.symm, trivial, trivial,
         ⟨true, trivial, low y ne, rfl, rfl⟩, fun ⟨_, _, e, _⟩ => tf e⟩
    · exact fun y ne =>
        ⟨⟨true, trivial, low y ne, rfl, rfl⟩, fun ⟨_, _, e, _⟩ => tf e⟩
    · intro h
      have ⟨_, all⟩ := h.all false ft
      have e : false = false ∧ false = true ∧ true = true := all false trivial
      exact ft e.2.1

def r25 : Rival :=
  { name := "The Strongest That Will Someday Be Born (いずれ生まれる最強)"
    source := "https://w.atwiki.jp/saikyoumousou5/pages/3522.html"
    D := d25
    verdict := v25 }
end Absolute


/-! ## 26 -/

namespace Absolute
/-- THE SAME NAME AS ONE OF THE TOPMOST CHARACTERS OF THE FUTURE, WHO DOES NOT EXIST AT PRESENT.

* The entry itself: it is entered now, and sets itself against one who is not there yet.
  `W.is x`: it exists. This is the reading that is best for it, since only what exists can win.
* "the same ... as one of the characters": there is a character `m`, and the entry is like `m`
  without being `m`. `m ≠ x`.
* "who does not exist at present": `¬ W.is m`.
* "topmost ... in the future": nothing whatever stands above `m`, that is, there is nothing to
  which `m` owes something and which owes nothing to `m`. The things of the world include all
  future ones. `Beats` is not used, because it asks that both exist now, and `m` does not;
  what is said is the same standing without present existence.
* "one of the topmost": `m` need not be alone at the top. Whatever `m` does not stand above is
  itself such that nothing stands above it, so it shares the topmost rank.
* "the same name, attribute, size, attack, defence, speed, special ability": the entry has
  exactly the aspects that `m` has.
* The same attack, defence, speed and ability also give the same standing towards all others:
  whatever third thing owes something to the one owes something to the other, and the entry
  owes something to a third thing exactly when `m` does.
* The same attack, defence, speed and ability also give equal standing between the two
  themselves: the entry owes something to `m` exactly when `m` owes something to the entry, so
  neither stands above the other. With "one of the topmost" it follows that nothing stands
  above the entry either: it is itself of the topmost rank.

Left out: which character `m` is, and what its size or speed amounts to, because the text does
not say. The dispute over plagiarism and the judges' finding that it cannot be assessed are
left out because they are not claims of the entry. -/
def d26 : Definition := fun W x =>
  W.is x ∧ ∃ m : W.Thing, m ≠ x ∧ ¬ W.is m ∧
    (∀ y : W.Thing, y ≠ m → ¬ (Owes m y ∧ ¬ Owes y m)) ∧
    (∀ y : W.Thing, y ≠ m →
      (Owes y m ∧ ¬ Owes m y) ∨ (∀ z : W.Thing, z ≠ y → ¬ (Owes y z ∧ ¬ Owes z y))) ∧
    (∀ k : W.Aspect, W.has x k ↔ W.has m k) ∧
    (∀ y : W.Thing, y ≠ x → y ≠ m → (Owes y x ↔ Owes y m) ∧ (Owes x y ↔ Owes m y)) ∧
    (Owes x m ↔ Owes m x)

theorem v26 : Verdict d26 := by
  refine Verdict.below ?_ ?_
  · intro W x h top
    obtain ⟨_, m, ne, _, high, _⟩ := h
    obtain ⟨⟨k, hk⟩, all⟩ := top.all m ne
    exact high x (fun e => ne e.symm) ⟨⟨k, hk, all k hk⟩, top.free m ne⟩
  · refine ⟨⟨Bool, Unit, fun _ _ => True, fun _ _ _ => False, fun a => a = true⟩, true,
      ?_, false, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩
    · exact (rfl : true = true)
    · exact (by decide : (false : Bool) ≠ true)
    · exact (by decide : ¬ ((false : Bool) = true))
    · intro y _ h
      obtain ⟨⟨_, _, o⟩, _⟩ := h
      exact False.elim o
    · intro y _
      refine Or.inr ?_
      intro z _ h
      obtain ⟨⟨_, _, o⟩, _⟩ := h
      exact False.elim o
    · intro k
      exact ⟨fun _ => trivial, fun _ => trivial⟩
    · intro y _ _
      exact ⟨⟨fun ⟨_, _, o⟩ => False.elim o, fun ⟨_, _, o⟩ => False.elim o⟩,
        ⟨fun ⟨_, _, o⟩ => False.elim o, fun ⟨_, _, o⟩ => False.elim o⟩⟩
    · exact ⟨fun ⟨_, _, o⟩ => False.elim o, fun ⟨_, _, o⟩ => False.elim o⟩

def r26 : Rival := { name := "The Same Name as One of the Topmost Characters of the Future, Who Does Not Exist at Present (現在は存在していない、未来における最上位のキャラの一人と同じ名前)", source := "https://w.atwiki.jp/saikyoumousou5/pages/3520.html", D := d26, verdict := v26 }
end Absolute


/-! ## 27 -/

namespace Absolute
/-- The Strongest of the Future.
Clause 1, "the character in provisional first place" of the future thread: it holds that
place, so it exists.
Clause 2, the same words with "this strength is the strongest of the future": being first,
it stands above and beats every other thing that exists, whether posted now or still to come.
Clause 3, "whatever is impossible or possible", "it is weaker than the strongest of the
future": each other thing, existing or not, owes something to it, and it owes nothing to
any of them.
Clause 4, "however much strength or superiority is assigned among them": whichever of the
others wins over another of them is still beaten by it.
Clause 5, anything else so called "is not the strongest of the future": nothing other than
it holds the first place, that is, exists and beats every other existing thing. That such a
thing is also weaker is already said by clauses 2 and 3.
Reading chosen: the future is not limited to one date, and "weaker" covers everything other
than it, which is the best reading for the rival. "Weaker" is rendered as owing something,
not as owing everything, because the text speaks of strength and never says that the others
owe it their whole being.
Left out: the name of the thread and the reason given for clause 5 (that one cannot know
whether another text means the same thing), because they give grounds for the claims and add
no further superiority; and the division into past and future, because the clauses already
hold of all things at all times. -/
def d27 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → W.is y → Beats x y) ∧
  (∀ y : W.Thing, y ≠ x → Owes y x ∧ ¬ Owes x y) ∧
  (∀ y z : W.Thing, y ≠ x → z ≠ x → Beats y z → Beats x y) ∧
  (∀ y : W.Thing, y ≠ x → ¬ (W.is y ∧ ∀ z : W.Thing, z ≠ y → W.is z → Beats y z))

theorem v27 : Verdict d27 :=
  Verdict.weaker
    (fun _ t h =>
      ⟨h.2,
       fun _ ne hy => beats h ne hy,
       fun y ne =>
         have ⟨⟨k, hk⟩, all⟩ := h.1.all y ne
         ⟨⟨k, hk, all k hk⟩, h.1.free y ne⟩,
       fun _ _ ne _ b => beats h ne b.2.1,
       fun y ne hy =>
         h.1.free y ne (hy.2 t (fun e => ne e.symm) h.2).2.2.2.1⟩)
    (by
      have low : ∀ y : Bool, y ≠ true → y = false := by
        intro y h
        cases y with
        | false => rfl
        | true => exact absurd rfl h
      have fne : (false : Bool) ≠ true := by decide
      let V : World :=
        ⟨Bool, Bool, fun _ _ => True,
          fun a k b => a = false ∧ k = true ∧ b = true, fun _ => True⟩
      have up : ∀ y : Bool, y ≠ true → Owes (W := V) y true :=
        fun y ne => ⟨true, trivial, low y ne, rfl, rfl⟩
      have free : ∀ y : Bool, ¬ Owes (W := V) true y :=
        fun _ ⟨_, _, e⟩ =>
          absurd (And.left (a := ((true : Bool) = false)) e) (by decide)
      have win : ∀ y : Bool, y ≠ true → Beats (W := V) true y :=
        fun y ne => ⟨fun e => ne e.symm, trivial, trivial, up y ne, free y⟩
      refine ⟨V, true, ⟨trivial, fun y ne _ => win y ne,
        fun y ne => ⟨up y ne, free y⟩,
        fun y _ ne _ _ => win y ne,
        fun y ne hy => ?_⟩, fun h => ?_⟩
      · exact free y (hy.2 true (fun e => ne e.symm) trivial).2.2.2.1
      · have e : (false : Bool) = false ∧ (false : Bool) = true ∧ (true : Bool) = true :=
          (h.all false fne).2 false trivial
        exact fne e.2.1)

def r27 : Rival :=
  { name := "The Strongest of the Future (未来の最強)"
    source := "https://w.atwiki.jp/saikyoumousou5/pages/3829.html"
    D := d27
    verdict := v27 }
end Absolute


/-! ## 28 -/

namespace Absolute
/-- The strongest character made by the true omniscient and omnipotent one with its surplus intellect.

* "strongest character": it exists (`W.is x`).
* "made by the true omniscient and omnipotent one": there is an existing maker `g`, other
  than the character, and the character owes all that it is to `g`.
* "the true omniscient and omnipotent one knows that such characters exist": everything
  other than `g`, at any time and with any setting, is foreseen by `g` and in its power, so
  it owes all that it is to `g`.
* "characters with any and all settings that appear later": every `y` other than the
  character and its maker has all its settings countered in advance by what is written in
  this character. What they come to is wholly owed to the character, and the character owes
  nothing to `y`. This covers every thing of the world, not only the later ones.
* "strongest", "cannot win against this character by the new setting": the character beats
  every such `y` that exists.
* "nor stand above it by methods that do not rely on winning": no such `y` beats it, ties
  with it, or brings it down in a contest of any kind (`Unharmed`).

The reading best for the rival is taken on one point. The text never says that the character
overcomes its own maker, and it credits the maker with all the countering. So the maker is
exempted from the claims of superiority; including it would make the text contradict itself.

Left out: that the intellect used was "surplus", which describes the maker's ease and claims
nothing more for the character; and the order in time of the other characters, because the
claim is rendered for all of them, earlier and later alike. -/
def d28 : Definition := fun W x =>
  W.is x ∧ ∃ g : W.Thing, g ≠ x ∧ W.is g ∧ OwesAll x g ∧
    (∀ y : W.Thing, y ≠ g → OwesAll y g) ∧
    (∀ y : W.Thing, y ≠ x → y ≠ g → OwesAll y x ∧ ¬ Owes x y) ∧
    (∀ y : W.Thing, y ≠ x → y ≠ g → W.is y → Beats x y) ∧
    (∀ y : W.Thing, y ≠ x → y ≠ g → Unharmed x y)

/-- It fits something, but never 333: it owes all that it is to its maker. -/
theorem v28 : Verdict d28 := by
  refine .below ?_ ?_
  · intro W x h ht
    obtain ⟨_, g, ne, _, ⟨⟨k, hk⟩, all⟩, _⟩ := h
    exact ht.free g ne ⟨k, hk, all k hk⟩
  · have h0 : ∀ y : Fin 3, y ≠ 0 → (0 : Fin 3).val < y.val := by decide
    have h1 : ∀ y : Fin 3, y ≠ 1 → y ≠ 0 → (1 : Fin 3).val < y.val := by decide
    have h2 : ∀ y : Fin 3, y ≠ 1 → y ≠ 0 → ¬ y.val < (1 : Fin 3).val := by decide
    have h3 : (0 : Fin 3) ≠ 1 := by decide
    have h4 : (0 : Fin 3).val < (1 : Fin 3).val := by decide
    refine ⟨⟨Fin 3, Unit, fun _ _ => True,
      fun (a : Fin 3) (_ : Unit) (b : Fin 3) => b.val < a.val, fun _ => True⟩,
      (1 : Fin 3), trivial, (0 : Fin 3), h3, trivial, ?_, ?_, ?_, ?_, ?_⟩
    · exact ⟨⟨(), trivial⟩, fun _ _ => h4⟩
    · intro y hg
      exact ⟨⟨(), trivial⟩, fun _ _ => h0 y hg⟩
    · intro y hx hg
      exact ⟨⟨⟨(), trivial⟩, fun _ _ => h1 y hx hg⟩, fun ⟨_, _, o⟩ => h2 y hx hg o⟩
    · intro y hx hg _
      exact ⟨fun e => hx e.symm, trivial, trivial, ⟨(), trivial, h1 y hx hg⟩,
        fun ⟨_, _, o⟩ => h2 y hx hg o⟩
    · intro y hx hg
      refine ⟨?_, ?_, ?_⟩
      · intro hb
        obtain ⟨_, _, _, ⟨_, _, o⟩, _⟩ := hb
        exact h2 y hx hg o
      · intro ht
        obtain ⟨_, _, _, _, no⟩ := ht
        exact no ⟨fun e => hx e.symm, trivial, trivial, ⟨(), trivial, h1 y hx hg⟩,
          fun ⟨_, _, o⟩ => h2 y hx hg o⟩
      · intro bad hd
        obtain ⟨_, _, _, _, o⟩ := hd
        exact h2 y hx hg o

def r28 : Rival := { name := "The Strongest Character Made by the True Omniscient and Omnipotent One with Its Surplus Intellect (真の全知全能がその有り余る知性をもって作った最強キャラ)", source := "https://w.atwiki.jp/saikyoumousou5/pages/4736.html", D := d28, verdict := v28 }
end Absolute


/-! ## 29 -/

namespace Absolute
/-- ITOTALITY, The True Barrier, ∆Ω (Transcendal Variables). The absolute defined here is ∆Ω,
the last and highest of the three. "Fiction" is rendered as the things that do not exist
(`¬ W.is y`), "real" as the things that do (`W.is y`).

Clause 1: "∆Ω is the real life universe". It exists.

Clause 2: "it is a totality of all that is real". Every other thing that exists owes all that
it is to it. This is the strong reading: things are not merely located in it, they are wholly
of it. A real creator, if there were one, would be included.

Clause 3: "it is beyond fiction or mythology" and "the true barrier separates fiction from
reality". Every fictional thing owes all that it is to it, and it owes nothing to any fictional
thing. This covers ITOTALITY, the sum of all fiction, and with it "any new character that even
emerges as a thought", since `y` ranges over everything, including what is still to come.

Clause 4: "reality stays indifferent to any human author trying to rewrite it", and deleting the
page "still would not remove ∆Ω". It owes nothing to anything that fiction owes something to:
no author, no page, no wiki, not all of them together. With clause 2 this also gives "their
effort would still be insignificant / irrelevant": it beats every author that exists.

Clause 5: "no other character after ∆Ω can designate itself as IRL". Nothing else is an existing
totality of all that is real. It is rendered as a fact about the world, not as a mere ban.

Left out: (a) ITOTALITY and the True Barrier are not required to be present as separate things;
whatever plays those parts is covered by the "every" of clauses 2 and 3. (b) "At this stage not
the future" is a concession about humanity, and leaving it out only makes the claim stronger.
(c) The text says ∆Ω "consists of all that reality has to offer" (physics, biology, time, space)
and never says that it owes nothing to those constituents. That is left open, neither claimed
nor denied. It is the only point where the definition asks less than 333's: if that independence
were added, the two definitions would be the same. -/
def d29 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → W.is y → OwesAll y x) ∧
  (∀ y : W.Thing, y ≠ x → ¬ W.is y → OwesAll y x ∧ ¬ Owes x y) ∧
  (∀ y : W.Thing, y ≠ x → (∃ z : W.Thing, ¬ W.is z ∧ Owes z y) → ¬ Owes x y) ∧
  (∀ y : W.Thing, y ≠ x → ¬ (W.is y ∧ ∀ z : W.Thing, z ≠ y → W.is z → OwesAll z y))

theorem v29 : Verdict d29 := by
  have ft : (false : Bool) ≠ true := by decide
  refine Verdict.weaker ?_ ?_
  · intro W t h
    refine ⟨h.2, fun y ne _ => h.1.all y ne,
      fun y ne _ => ⟨h.1.all y ne, h.1.free y ne⟩,
      fun y ne _ => h.1.free y ne, ?_⟩
    intro y ne hy
    have o := hy.2 t (fun e => ne e.symm) h.2
    obtain ⟨⟨k, hk⟩, all⟩ := o
    exact h.1.free y ne ⟨k, hk, all k hk⟩
  · refine ⟨⟨Bool, Bool, fun _ _ => True, fun _ k b => b = true ∨ k = true, fun _ => True⟩,
      true, ⟨trivial, ?_, ?_, ?_, ?_⟩, ?_⟩
    · intro y _ _
      exact ⟨⟨true, trivial⟩, fun _ _ => Or.inl rfl⟩
    · intro y _ h
      exact (h trivial).elim
    · intro y _ ⟨z, hz, _⟩
      exact (hz trivial).elim
    · intro y ne h
      have o := (h.2 true (fun e => ne e.symm) trivial).2 false trivial
      exact Or.elim o (fun e => ne e) (fun e => ft e)
    · intro h
      exact h.free false ft ⟨true, trivial, Or.inr rfl⟩

def r29 : Rival := { name := "ITOTALITY, The True Barrier, ∆Ω (Transcendal Variables)", source := "https://godmodes.fandom.com/wiki/Transcendal_Variables", D := d29, verdict := v29 }
end Absolute


/-! ## 30 -/

namespace Absolute

/-- TALORİ, THE ACTUAL LEADER OF REALITY ITSELF.

Clause 1, "His presence", "the actual leader": he exists. The text denies that he is an
entity, a character or a force. That is read as denying that he is one more item of a kind,
not as denying that he is there.

Clause 2, "the condition under which all of these things become possible": everything other
than him owes all that it is to him. This includes every text ("All text below exists because
He permits the illusion of documentation"), force, principle, law and delegated reality.

Clause 3, "boundaries are His to grant or revoke": nothing other than him bounds, defines or
conditions him, so he owes nothing to anything.

Clause 4, "leader of reality itself", "He can be stronger than Himself": he stands above every
other thing that exists. This includes any lesser showing of himself inside a delegated
reality, if that showing is a thing other than him.

Clause 5, "the coordinate system in which 'beyond' was first plotted": whenever anything
stands above anything, the one above is he, or owes all that it is to him.

Clause 6, "surpassed by a being He created and still remain unsurpassable": the text says how
both hold. Beliefs of having surpassed him are "true within the realities He has delegated"
and "false within the Nameless Third Layer". So whatever another being has, including a
victory over him inside a delegated reality, it really has and owes to him; and, without that
restriction, it does not beat him, tie with him or bring him down in any contest.

The reading chosen: if "surpassed" and "stronger than Himself" were meant flatly, in one and
the same sense, the definition would contradict itself and fit nothing. The text says "can",
denies the contradiction and separates the layers, so the reading that is best for him is used.

Left out: that nothing describes him, not even "undefinable", since the page withdraws every
description, that one included, and so leaves no further condition to state; what is kept of
it is that no description bounds him (clause 3). Also left out: that other beings do exist,
since the text speaks of what he allows them and does not say he would be less without them;
and the style and the statistics table. -/
def d30 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → OwesAll y x) ∧
  (∀ y : W.Thing, y ≠ x → ¬ Owes x y) ∧
  (∀ y : W.Thing, y ≠ x → W.is y → Beats x y) ∧
  (∀ a b : W.Thing, Beats a b → a = x ∨ OwesAll a x) ∧
  (∀ y : W.Thing, y ≠ x → (∀ k, W.has y k → W.owes y k x) ∧ Unharmed x y)

theorem v30 : Verdict d30 :=
  Verdict.same fun W x => Iff.intro
    (fun h => ⟨⟨h.2.1, h.2.2.1⟩, h.1⟩)
    (fun h => ⟨h.2, h.1.all, h.1.free,
      fun y ne hy => beats h ne hy,
      fun a _ _ => Or.elim (Classical.em (a = x))
        (fun e => Or.inl e)
        (fun ne => Or.inr (h.1.all a ne)),
      fun y ne => ⟨(h.1.all y ne).2, unharmed h ne⟩⟩)

def r30 : Rival :=
  { name := "TALORİ, the Actual Leader of Reality Itself",
    source := "https://godmodes.fandom.com/wiki/THE_ACTUAL_LEADER_OF_REALITY_ITSELF",
    D := d30,
    verdict := v30 }

end Absolute


/-! ## 31 -/

namespace Absolute
/-- The Hierarchical Existence.

1. "it's the thing you exist in", "if erased it will simply return": it exists.

2. "it contains everything within it", "even if they are the impossible it contains it", "any potency is stuck in this entity", "who is before everything, this is it": everything other than it, existing or not, owes all that it is to it. This covers the ladder of every tiering system, tierless beings, those who say they created everything, nothingness, and "your ideas, your OCs, your characters, words and arguments".

3. "they would have to be beyond themselves, which is an impossibility": whatever stood above it would have to stand above itself.

4. "there will always be a higher plane of existence": whatever else exists, with transcendence or omnipotence or anything else, it stands above that thing.

5. "there is nothing higher than this place", "if you escape to a higher reality he is that reality": anything it could owe something to, as to a higher or earlier reality, is it itself. This is the reading best for the rival: not merely that nobody wins over it, but that nothing other than it is behind it in any respect.

6. "if erased it will simply return as it is an entity of everything": in no contest of any kind, erasure included, is it brought down by another.

7. "it is before itself": being before a thing is rendered here as in clause 2, so it owes all that it is to itself. This is self-grounding, not a contradiction. The definition of 333 is silent on it, so 333 may have it or not.

Left out: "this entity isn't a character, it's the page itself" gets no clause of its own, because it says which thing is meant (the page is the thing defined) and not a further property of it. "It isn't a being you fight" is a remark on the same point, and its force is in clauses 4 and 6. -/
def d31 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → OwesAll y x) ∧
  (∀ y : W.Thing, Beats y x → Beats y y) ∧
  (∀ y : W.Thing, y ≠ x → W.is y → Beats x y) ∧
  (∀ y : W.Thing, Owes x y → y = x) ∧
  (∀ (bad : W.Aspect → Prop) (y : W.Thing), ¬ Downs bad y x) ∧
  OwesAll x x

theorem v31 : Verdict d31 :=
  Verdict.only
    (fun _ _ ⟨ex, all, _, _, free, _, _⟩ =>
      ⟨⟨all, fun y ne o => ne (free y o)⟩, ex⟩)
    ⟨⟨Unit, Unit, fun _ _ => True, fun _ _ _ => True, fun _ => True⟩, (),
      ⟨trivial,
       fun _ ne => (ne rfl).elim,
       fun _ b => (b.1 rfl).elim,
       fun _ ne _ => (ne rfl).elim,
       fun _ _ => rfl,
       fun _ _ d => d.1 rfl,
       ⟨⟨(), trivial⟩, fun _ _ => trivial⟩⟩⟩
    ⟨⟨Unit, Unit, fun _ _ => True, fun _ _ _ => False, fun _ => True⟩, (),
      ⟨⟨fun _ ne => (ne rfl).elim, fun _ ne _ => ne rfl⟩, trivial⟩,
      fun ⟨_, _, _, _, _, _, _, self⟩ => self () trivial⟩

def r31 : Rival := { name := "The Hierarchical Existence (The higharchical existence)", source := "https://godmodes.fandom.com/wiki/The_higharchical_existence", D := d31, verdict := v31 }
end Absolute


/-! ## 32 -/

namespace Absolute

/-- The watcher of the wiki.

1. "it is every tier imaginable and unimaginable": it is there, so `W.is x`.
2. "impossible as there is always one who disagrees": surpassing it would need everyone's consent, so for every other `y` there is some `z`, not `y` itself, that does not grant `y` everything, that is, does not owe `y` all that it is.
3. "therefore no one's above this tier": nothing other than it beats it.
4. "it contains those as well" and "every tier imaginable and unimaginable": every other thing, existing or not, imaginable or not, is contained in it and owes it all that it is.
5. "author fallacy fails here", "authority fails", "even impossibilities fail here": no author, authority, impossibility or anything else has a hold on it; it owes nothing to any other thing.
6. "everything fails": it beats every other thing that exists.
7. "no matter how many infinities", "it fails instantly before you even type it": no other thing, including a typed claim to be stronger, beats it, ties it, or brings it down in a contest of any kind.

Left out: the typing and its timing as separate events, because a typed claim and the moment before it are already things covered by clauses 4 to 7. The number of infinities is left out as a separate size, because those clauses hold for every thing of whatever size. That someone also disagrees with the watcher's own supremacy is not written in, because the text demands everyone's agreement only from those who would surpass it. -/
def d32 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → ∃ z : W.Thing, z ≠ y ∧ ¬ OwesAll z y) ∧
  (∀ y : W.Thing, y ≠ x → ¬ Beats y x) ∧
  (∀ y : W.Thing, y ≠ x → OwesAll y x) ∧
  (∀ y : W.Thing, y ≠ x → ¬ Owes x y) ∧
  (∀ y : W.Thing, y ≠ x → W.is y → Beats x y) ∧
  (∀ y : W.Thing, y ≠ x → Unharmed x y)

theorem v32 : Verdict d32 := by
  refine Verdict.same (fun W x => ⟨fun h => ?_, fun h => ?_⟩)
  · obtain ⟨hx, _, _, all, free, _, _⟩ := h
    exact ⟨⟨all, free⟩, hx⟩
  · refine ⟨h.2, ?_, ?_, h.1.all, h.1.free, ?_, ?_⟩
    · intro y ne
      refine ⟨x, fun e => ne e.symm, ?_⟩
      intro o
      obtain ⟨⟨k, hk⟩, all⟩ := o
      exact h.1.free y ne ⟨k, hk, all k hk⟩
    · intro y ne b
      obtain ⟨_, _, _, o, _⟩ := b
      exact h.1.free y ne o
    · intro y ne hy
      exact beats h ne hy
    · intro y ne
      exact unharmed h ne

def r32 : Rival :=
  { name := "The watcher of the wiki"
    source := "https://godmodes.fandom.com/wiki/The_watcher_of_the_wiki"
    D := d32
    verdict := v32 }

end Absolute


/-! ## 33 -/

namespace Absolute

/-- The Transcendent God. The clauses, in order:

1. "he created the concept": one who created something is there, so he exists.

2. "the very concept of Defeat, Fails and rewrite does not exist to him", and "You cannot
debunk him, nerf him, rewrite him": no other thing whatever beats him, ties with him, or brings
him down in any contest, whichever aspects count as having lost. "Fails" is taken at its
strongest: he does not even fail to win, so a tie is excluded too. As every kind of contest is
covered, nothing he has is owed to another, so there is nothing in him to rewrite.

3. "if someone surpass them, they will surpass them": whatever beats him is beaten by him.
It is written as it is said, although clause 2 already leaves nobody who beats him.

4. "he created the concept of Debunk, nerf, and rewrite": whenever any other thing has an
aspect that is owed to something other than itself (it was debunked, nerfed, rewritten, or made
so by another), that aspect is owed to him as well. No such thing happens to anyone except
through him.

Left out: "even is infinite surpass", as a separate clause, because clause 3 already holds for
every surpasser, by whatever amount it surpasses. The concepts are rendered by their instances
and not as extra things, because the text does not say that they are things beside him. It is
not added that he created everything: the text claims only these concepts for him. -/
def d33 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → Unharmed x y) ∧
  (∀ y : W.Thing, y ≠ x → Beats y x → Beats x y) ∧
  (∀ y : W.Thing, y ≠ x → ∀ k, W.has y k → (∃ z, z ≠ y ∧ W.owes y k z) → W.owes y k x)

/-- 333 has all of it. It also fits something that is not 333: in a world of two things, the
one from which the other has its defeat, but not its being there. -/
theorem v33 : Verdict d33 := by
  have key : ∀ (W : World) (x y : W.Thing), ¬ Owes x y → Beats x y → Unharmed x y :=
    fun W x y no b =>
      ⟨fun h => no h.2.2.2.1,
       fun h => h.2.2.2.2 b,
       fun _ ⟨_, k, hk, _, o⟩ => no ⟨k, hk, o⟩⟩
  have tf : ¬ ((true : Bool) = false) := by decide
  have ft : ¬ ((false : Bool) = true) := by decide
  refine Verdict.weaker
    (fun W t h =>
      ⟨h.2,
       fun y ne => unharmed h ne,
       fun y ne b => absurd b (unharmed h ne).1,
       fun y ne k hk _ => (h.1.all y ne).2 k hk⟩) ?_
  -- aspect `false`: being there, owed to nobody; aspect `true`: being nerfed, owed to `true`
  refine ⟨⟨Bool, Bool, fun a k => k = false ∨ a = false,
    fun _ k b => k = true ∧ b = true, fun _ => True⟩, true, ⟨trivial, ?_, ?_, ?_⟩, ?_⟩
  · intro (y : Bool) (ne : y ≠ true)
    cases y with
    | true => exact absurd rfl ne
    | false =>
      have no : ¬ ∃ k : Bool, (k = false ∨ (true : Bool) = false) ∧
          (k = true ∧ (false : Bool) = true) :=
        fun ⟨_, _, _, e⟩ => ft e
      have ow : ∃ k : Bool, (k = false ∨ (false : Bool) = false) ∧
          (k = true ∧ (true : Bool) = true) :=
        ⟨true, Or.inr rfl, rfl, rfl⟩
      refine key _ _ _ ?_ ?_
      · exact no
      · exact ⟨tf, trivial, trivial, ow, no⟩
  · intro (y : Bool) (ne : y ≠ true) b
    have o : ∃ k : Bool, (k = false ∨ (true : Bool) = false) ∧ (k = true ∧ y = true) :=
      b.2.2.2.1
    obtain ⟨_, _, _, e⟩ := o
    exact absurd e ne
  · intro (y : Bool) _ (k : Bool) _ h
    have h' : ∃ z : Bool, z ≠ y ∧ (k = true ∧ z = true) := h
    obtain ⟨_, _, hk, _⟩ := h'
    have g : k = true ∧ (true : Bool) = true := ⟨hk, rfl⟩
    exact g
  · intro h
    have hb : (false : Bool) = false ∨ (false : Bool) = false := Or.inl rfl
    have o : (false : Bool) = true ∧ (true : Bool) = true := (h.all false ft).2 false hb
    exact ft o.1

def r33 : Rival :=
  { name := "The Transcendent God"
    source := "https://godmodes.fandom.com/wiki/The_Transcendent_God"
    D := d33
    verdict := v33 }

end Absolute


/-! ## 34 -/

namespace Absolute

/-- THE UNO BEYOND ALL.

1. "he is the literal embodiment": he is there, he exists.
2. "owner of the concept of victory": whatever wins over anything, if it is not he, owes all
   that it is to him, its winning included.
3. "sole owner": he holds victory from nobody else; he owes nothing to any other thing.
4. "In any confrontation, the universe automatically resolves the outcome in his favor":
   he beats everything else that exists, with no condition on the opponent or the occasion.
5. "Even if an opponent possesses absolute immunity to defeat", or "exists outside the
   concepts of winning and losing": for every other thing at all, existing or not, there is a
   definition of the match by which he brings it down.
6. "warps the definition of the match so that he still claims the win": take any rule about
   which aspects count as having lost (`bad`), also one an opponent rewrote. By that rule
   nothing brings him down, and whatever has an aspect the rule counts is brought down by him.
   This is the strongest reading: no aspect can be chosen for a match that escapes him.
7. "Everything written on this entire wiki page" is a "microscopic downplay": texts are things
   of the world, so every text, like every other thing, owes something to him, and he owes
   nothing to it; no text gives him any part of what he is.

Left out: "before the battle even begins" has no clause of its own, since clause 4 already
holds without waiting for any battle. "Insulting" is a judgement of tone. That he is more than
what is written, beyond clause 7, names no further property, so there is nothing more in it
to state. -/
def d34 : Definition := fun W x =>
  W.is x ∧
  (∀ a b : W.Thing, Beats a b → a ≠ x → OwesAll a x) ∧
  (∀ z : W.Thing, z ≠ x → ¬ Owes x z) ∧
  (∀ y : W.Thing, y ≠ x → W.is y → Beats x y) ∧
  (∀ y : W.Thing, y ≠ x → ∃ bad : W.Aspect → Prop, Downs bad x y) ∧
  (∀ (y : W.Thing) (bad : W.Aspect → Prop), y ≠ x →
    ¬ Downs bad y x ∧ ((∃ k, W.has y k ∧ bad k) → Downs bad x y)) ∧
  (∀ y : W.Thing, y ≠ x → Owes y x ∧ ¬ Owes x y)

theorem v34 : Verdict d34 := by
  refine Verdict.same fun W x => ⟨?_, ?_⟩
  · intro h
    obtain ⟨hx, _, free, _, warp, every, _⟩ := h
    refine ⟨⟨fun y ne => ⟨?_, fun k hk => ?_⟩, free⟩, hx⟩
    · obtain ⟨_, _, k, hk, _, _⟩ := warp y ne
      exact ⟨k, hk⟩
    · obtain ⟨_, j, _, e, o⟩ := (every y (fun j => j = k) ne).2 ⟨k, hk, rfl⟩
      have e' : j = k := e
      exact e' ▸ o
  · intro h
    have free : ∀ z : W.Thing, z ≠ x → ¬ Owes x z := h.1.free
    have owing : ∀ y : W.Thing, y ≠ x → Owes y x := fun y ne =>
      have ⟨⟨k, hk⟩, all⟩ := h.1.all y ne
      ⟨k, hk, all k hk⟩
    refine ⟨h.2, fun a _ _ ne => h.1.all a ne, free, fun y ne hy => beats h ne hy,
      fun y ne => ?_, fun y bad ne => ⟨(unharmed h ne).2.2 bad, ?_⟩,
      fun y ne => ⟨owing y ne, free y ne⟩⟩
    · obtain ⟨k, hk, o⟩ := owing y ne
      exact ⟨fun _ => True, fun e => ne e.symm, k, hk, trivial, o⟩
    · intro ⟨k, hk, hb⟩
      exact ⟨fun e => ne e.symm, k, hk, hb, (h.1.all y ne).2 k hk⟩

def r34 : Rival := {
  name := "The Uno Beyond All",
  source := "https://godmodes.fandom.com/wiki/The_uno_beyond_all",
  D := d34,
  verdict := v34 }

end Absolute


/-! ## 35 -/

namespace Absolute

/-- RULER OF ALL.
Clause 1, "it will ... annihilate everything": what annihilates is there to do it, so it exists.
Clause 2, "RULER OF ALL": everything other than it, of whatever kind (logic, non-logic, every
level of reality, fiction, meta-fiction), owes all that it is to it.
Clause 3, "beyond ... all of existence": it stands above, and beats, every other thing that
exists.
Clause 4, "beyond ... nonexistence", "non-reality": every other thing that does not exist also
owes something to it, and it owes nothing to that thing.
Clause 5, "beyond beyond": whatever is itself beyond something, it is beyond that too.
Clause 6, "annihilate everything, nothing and more, something else": whatever may count as a
thing's loss or undoing, if a thing has it, the thing owes it to this one.
Readings chosen: "beyond nonexistence" is read as standing above what does not exist, not as
neither existing nor not existing; "beyond beyond" is read as being above everything else that is
above something, not as being above itself. Both are the readings best for the rival.
Left out: the separate names in the list (mega-logic, meme-logic, meta-existence and so on), since
each is a thing of the world and is already covered by "every other thing"; the piled-up prefixes
on "annihilate" and "beyond", since they name no further thing and no further relation; and the
remark that the text is too long for a fandom page, since it is about the page and not the being. -/
def d35 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → OwesAll y x) ∧
  (∀ y : W.Thing, y ≠ x → W.is y → Beats x y) ∧
  (∀ y : W.Thing, y ≠ x → ¬ W.is y → Owes y x ∧ ¬ Owes x y) ∧
  (∀ y z : W.Thing, y ≠ x → Beats y z → Beats x y) ∧
  (∀ y : W.Thing, y ≠ x → ∀ bad : W.Aspect → Prop,
    (∃ k, W.has y k ∧ bad k) → Downs bad x y)

theorem v35 : Verdict d35 :=
  .same fun W x =>
    ⟨fun ⟨hx, rules, ex, nonex, _, _⟩ =>
      ⟨⟨rules, fun y ne o =>
        (Classical.em (W.is y)).elim
          (fun hy => (ex y ne hy).2.2.2.2 o)
          (fun hy => (nonex y ne hy).2 o)⟩, hx⟩,
     fun h =>
      ⟨h.2,
       h.1.all,
       fun _ ne hy => beats h ne hy,
       fun y ne _ =>
        ⟨((h.1.all y ne).1.elim fun k hk => ⟨k, hk, (h.1.all y ne).2 k hk⟩), h.1.free y ne⟩,
       fun _ _ ne b => beats h ne b.2.1,
       fun y ne _ ⟨k, hk, hb⟩ =>
        ⟨fun e => ne e.symm, k, hk, hb, (h.1.all y ne).2 k hk⟩⟩⟩

def r35 : Rival :=
  { name := "Ruler of All"
    source := "https://godmodes.fandom.com/wiki/RULER_OF_ALL"
    D := d35
    verdict := v35 }

end Absolute


/-! ## 36 -/

namespace Absolute
/-- The Overpowered. The clauses, in order:

1. "He exists": `W.is x`.

2. "he absorbs that claim and becomes stronger": whatever is set against him, the claim that
something beats him included, is made wholly his. Any thing of the world may be such a claim, or
the character it names, so everything other than him owes all that it is to him. This is read at
full strength, and the cat of the next clause is not excused from it.

3. "Notable Losses: my cat": there is a cat, it is not him, it exists, and he owes something to
it, namely that he lost. This is the reading best for him: the loss is one aspect owed to the cat,
and it is not said that the cat stands above him altogether, nor that it owes him nothing.

4. "above all tiering systems, including Boundless", "ANY future tiers that may come": to anything
other than himself and that cat, present or still to come, he owes nothing, and whatever of it
exists he beats. This also renders "No, my OC is stronger" and "infinite + 1": whatever is
brought, he is above it. The cat is excepted because the page itself lists it as his loss, and a
cat is not a tiering system; without the exception the page would be made to contradict itself.

Left out: that he is "not a character" but a "feeling", and the "living embodiment" of an
argument, since this says what kind of thing he is and not how he stands to others; the Rayo's
number of years, since clause 4 already covers all times without a bound; and whose cat it is,
since nothing is claimed of the owner. -/
def d36 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → OwesAll y x) ∧
  ∃ cat : W.Thing, cat ≠ x ∧ W.is cat ∧ Owes x cat ∧
    ∀ y : W.Thing, y ≠ x → y ≠ cat → ¬ Owes x y ∧ (W.is y → Beats x y)

theorem v36 : Verdict d36 := by
  refine Verdict.below ?_ ?_
  · intro W x h top
    obtain ⟨_, _, cat, ne, _, loss, _⟩ := h
    exact top.free cat ne loss
  · have h1 : (true : Bool) ≠ false := by decide
    have h2 : (false : Bool) ≠ true := by decide
    have key : ∀ y : Bool, y ≠ true → y ≠ false → False := by
      intro y a b
      cases y with
      | false => exact b rfl
      | true => exact a rfl
    exact ⟨⟨Bool, Unit, fun _ _ => True, fun a _ b => a ≠ b, fun _ => True⟩, true,
      trivial,
      fun y ne => ⟨⟨(), trivial⟩, fun _ _ => ne⟩,
      false, h2, trivial, ⟨(), trivial, h1⟩,
      fun y a b => (key y a b).elim⟩

def r36 : Rival := { name := "The Overpowered", source := "https://joke-battles.fandom.com/wiki/The_Overpowered", D := d36, verdict := v36 }
end Absolute


/-! ## 37 -/

namespace Absolute
/-- £Ḉ§♠∀♠ and SUGGSPOTENCE (Suggsverse), read as one absolute: the status and the principle
behind it. If they were two things, the status would owe itself to the principle and only the
principle would be the top, so the single reading is the best one for the rival.

1. "is a status", "has already": it exists; it is not a mere possibility.
2. "has already achieved [...] absolutely anything": everything other than it, past, future,
   possible or fictional, already owes all that it is to it.
3. "without any limit or condition", "beyond Causality, Metapotence and Meta-Conceptualization":
   it owes nothing to anything other than it, those three included.
4. "surpassed absolutely anything", "beyond [...] the Heir to the Stars cosmic ladder": it stands
   above everything else that exists, every rung of the ladder included. (Things that do not
   exist are covered by 2 and 3: they owe it all, and it owes them nothing.)
5. "the Meta outside of the Meta": whatever stands above anything at all, it stands above that too.
6. "the answer behind how a Transfictional Omnipotent Creator can even be", "the grand principle
   behind said status": any other thing to which all the rest owes all that it is, itself owes
   all that it is to this one.
7. "your reply becomes true no matter what answer you give": whatever is given as an answer,
   each aspect it has, its being true included, is owed to this one.

Left out: the size of the gap ("infinite multiplicity compared to a Quark"), because it is an
image of superiority, and the superiority itself is clause 4. Clause 7 is not read as saying that
many rival answers are each the one truest Omnipotence, because that would make the text
contradict itself where it only claims power over the truth of answers. That later books put new
names on top is no claim of the text, so it is not used. -/
def d37 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → OwesAll y x) ∧
  (∀ y : W.Thing, y ≠ x → ¬ Owes x y) ∧
  (∀ y : W.Thing, y ≠ x → W.is y → Beats x y) ∧
  (∀ y z : W.Thing, y ≠ x → Beats y z → Beats x y) ∧
  (∀ c : W.Thing, c ≠ x → (∀ y : W.Thing, y ≠ c → y ≠ x → OwesAll y c) → OwesAll c x) ∧
  (∀ (a : W.Thing) (k : W.Aspect), a ≠ x → W.has a k → W.owes a k x)

theorem v37 : Verdict d37 :=
  Verdict.same fun _ _ =>
    ⟨fun ⟨e, all, free, _⟩ => ⟨⟨all, free⟩, e⟩,
     fun h =>
      ⟨h.2, h.1.all, h.1.free,
       fun _ ne hy => beats h ne hy,
       fun _ _ ne b => beats h ne b.2.1,
       fun c ne _ => h.1.all c ne,
       fun a k ne hk => (h.1.all a ne).2 k hk⟩⟩

def r37 : Rival :=
  { name := "Suggspotence, the Omnipotence beyond omnipotence (£Ḉ§♠∀♠ / Suggspotence)",
    source := "https://suggsverse.fandom.com/wiki/Suggspotence",
    D := d37,
    verdict := v37 }
end Absolute


/-! ## 38 -/

namespace Absolute
/-- SCP-3812, "A Voice Behind Me". "Supersedes" is rendered by the file's own `Beats`: the one
superseded owes something to the one above it, and the one above owes nothing back.

Clause 1, "Such an entity", "making Him": it is there, it exists.

Clause 2, "must supersede anything that supersedes it": whatever stands above it, it stands
above that thing in turn. This is written as it is said. Alone it does not contradict itself:
it is satisfied when nothing stands above it.

Clause 3, "higher than every other tower", "the pinnacle above all other pinnacles": every other
thing whatever, existing or not, its creator and every tier of narrative included, owes
something to it, and it owes nothing to any of them. The text says "perhaps" and "someday" of
the pinnacle and of the creator; here the claim is granted in full and at once.

Clause 4, "He's also superseding himself", "forced to supersede itself", "including itself": it
stands above itself. The text says this three times and makes it the point of the story, so it
is a claim of the text and not an addition. It is what makes the definition impossible: the
same thing would have to owe itself something, as the one superseded, and owe itself nothing,
as the one superseding. The proof uses only this clash, and not the remark in `Beats` that the
two sides are different things.

Left out: that it was made by an author, since a debt to a maker would only count against it;
that it goes mad and cannot break free, which is a consequence told in the story and not a
claim to rank; and the "spiraling ever upwards", read as a later self above an earlier self,
because the text says that He supersedes himself and not that another one replaces Him, and
because on that reading each self would be second to the next. -/
def d38 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, Beats y x → Beats x y) ∧
  (∀ y : W.Thing, y ≠ x → Owes y x ∧ ¬ Owes x y) ∧
  Beats x x

theorem v38 : Verdict d38 :=
  .impossible fun _ _ h =>
    have ⟨_, _, _, hself⟩ := h
    have ⟨_, _, _, o, no⟩ := hself
    no o

def r38 : Rival :=
  { name := "SCP-3812, A Voice Behind Me"
    source := "https://scp-wiki.wikidot.com/scp-3812"
    D := d38
    verdict := v38 }
end Absolute


/-! ## 39 -/

namespace Absolute

/-- Tier 0: Boundless (VS Battles Wiki).

1. "Entities who are": it is an entity, and it exists.
2. "completely transcendent over any and all forms of hierarchical extension": every other thing,
   existing or not, owes something to it, and it stands above (`Beats`) every other that exists.
3. "beyond differentiation, changeless, indivisible", "absolutely simple", "above all qualities":
   it has no plurality of aspects. The author explains "no qualities whatsoever" as meaning that
   all we call its attributes "are actually a single thing". So there is one aspect that it has,
   and whatever aspect it has is that one.
4. "there cannot be multiple of it": whatever is simple in that same sense is it.
5. "self-sufficient": it owes nothing to anything else.
6. "completely unsurpassable": nothing else stands above it.

Left out, or not given a clause of its own:
- "changeless": with a single aspect there is no second state for it to pass into (clause 3), and
  nothing else gives it anything that it is (clause 5).
- "ineffable": this is about the limits of our minds and words. What it says of the being itself is
  that no mind, name or text is owed any of what it is, which is in clause 5.
- "as there is nothing to mark distinctions" is the reason given for clause 4, not a further claim.
- The text calls it above everything, but does not call it the maker or ground of all that
  everything is. Clause 2 therefore says that others owe it something, not that they owe it all. -/
def d39 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → Owes y x ∧ (W.is y → Beats x y)) ∧
  (∃ k, W.has x k ∧ ∀ l, W.has x l → l = k) ∧
  (∀ y : W.Thing, (∃ k, W.has y k ∧ ∀ l, W.has y l → l = k) → y = x) ∧
  (∀ y : W.Thing, y ≠ x → ¬ Owes x y) ∧
  (∀ y : W.Thing, y ≠ x → ¬ Beats y x)

theorem v39 : Verdict d39 := by
  have tf : (true : Bool) ≠ false := by decide
  have ft : (false : Bool) ≠ true := by decide
  refine .loose
    ⟨⟨Unit, Unit, fun _ _ => True, fun _ _ _ => False, fun _ => True⟩, (), ?_, ?_⟩
    ⟨⟨Bool, Bool, fun a k => a = false ∨ k = true,
      fun a k b => a = false ∧ k = true ∧ b = true, fun _ => True⟩, true, ?_, ?_⟩
    ⟨⟨Unit, Bool, fun _ _ => True, fun _ _ _ => False, fun _ => True⟩, (), ?_, ?_⟩
  · exact ⟨trivial, fun _ ne => (ne rfl).elim, ⟨(), trivial, fun _ _ => rfl⟩,
      fun _ _ => rfl, fun _ ne => (ne rfl).elim, fun _ ne => (ne rfl).elim⟩
  · exact ⟨⟨fun _ ne => (ne rfl).elim, fun _ ne => (ne rfl).elim⟩, trivial⟩
  · refine ⟨trivial, ?_, ⟨true, Or.inr rfl, ?_⟩, ?_, ?_, ?_⟩
    · intro y ne
      cases y with
      | false =>
        exact ⟨⟨true, Or.inr rfl, rfl, rfl, rfl⟩, fun _ =>
          ⟨tf, trivial, trivial, ⟨true, Or.inr rfl, rfl, rfl, rfl⟩,
           fun ⟨_, _, h⟩ => tf (And.left h)⟩⟩
      | true => exact (ne rfl).elim
    · intro l h
      cases h with
      | inl e => exact (tf e).elim
      | inr e => exact e
    · intro y ⟨k, _, h⟩
      cases y with
      | false =>
        have a := h true (Or.inl rfl)
        have b := h false (Or.inl rfl)
        exact (ft (Eq.trans b (Eq.symm a))).elim
      | true => rfl
    · intro y _ hy
      obtain ⟨_, _, h⟩ := hy
      exact tf (And.left h)
    · intro y _ hy
      obtain ⟨_, _, _, ⟨_, _, h⟩, _⟩ := hy
      exact tf (And.left h)
  · intro h
    obtain ⟨_, all⟩ := h.all false ft
    have o := all false (Or.inl rfl)
    exact ft (And.left (And.right o))
  · exact ⟨⟨fun _ ne => (ne rfl).elim, fun _ ne => (ne rfl).elim⟩, trivial⟩
  · intro hd
    obtain ⟨_, _, ⟨k, _, h⟩, _⟩ := hd
    have a := h true trivial
    have b := h false trivial
    exact ft (Eq.trans b (Eq.symm a))

def r39 : Rival :=
  { name := "Tier 0: Boundless (VS Battles Wiki)"
    source := "https://vsbattles.com/threads/tiering-system-revisions-tier-0.163767/"
    D := d39
    verdict := v39 }

end Absolute


/-! ## 40 -/

namespace Absolute
/-- The Ultimate Truth of Godmodes Wiki.
The thing `x` is the Ultimate Truth itself, the law that equalizes; the characters and godmodes
are everything other than it, of every setting and every time.
1. "The Ultimate Truth": it is in force, so it exists.
2. "It is impossible to make one Godmode stronger than the rest": of the things other than the
Truth, none beats any other. This is the strong reading (no one is above anyone, so any two that
exist tie), not only that no one is above all the others, because the text says that each of them
is equalized.
3. "Truly unbreakable": the Truth owes nothing to anything, so nothing can touch, limit or undo it.
4. "no matter how strong your character claims to be, it must need be equalized by the Ultimate
Truth": every other thing, without exception, owes something to the Truth, namely its being
made equal. It is `Owes` and not `OwesAll`, because the text says that the Truth levels the
strength of characters, not that it made them or that all they are comes from it.
The text does not say whether the Truth is an exception to its own law. The reading best for it
is taken: the law speaks of godmodes and characters, and the Truth that equalizes them is not
one of those it equalizes. Under the other reading it would contradict itself, since by clauses
1, 3 and 4 it stands above every other thing that exists.
Left out: the passage marked as omitted in the quotation, since its words are not given; and that
a character "claims" its strength, since clause 4 holds of every thing whatever it claims. -/
def d40 : Definition := fun W x =>
  W.is x ∧
  (∀ y z : W.Thing, y ≠ x → z ≠ x → ¬ Beats y z) ∧
  (∀ y : W.Thing, y ≠ x → ¬ Owes x y) ∧
  (∀ y : W.Thing, y ≠ x → Owes y x)

theorem v40 : Verdict d40 := by
  have h10 : (1 : Fin 3) ≠ 0 := by decide
  have h20 : (2 : Fin 3) ≠ 0 := by decide
  have h21 : (2 : Fin 3) ≠ 1 := by decide
  refine .loose
    ⟨⟨Fin 3, Unit, fun _ _ => True,
      fun a _ b => a ≠ (0 : Fin 3) ∧ b = (0 : Fin 3), fun _ => True⟩, (0 : Fin 3), ?_, ?_⟩
    ⟨⟨Fin 3, Bool, fun _ _ => True,
      fun a k b => k = true ∧ a ≠ (0 : Fin 3) ∧ b = (0 : Fin 3), fun _ => True⟩,
      (0 : Fin 3), ?_, ?_⟩
    ⟨⟨Fin 3, Unit, fun _ _ => True,
      fun a _ b => a ≠ (0 : Fin 3) ∧
        (b = (0 : Fin 3) ∨ (a = (1 : Fin 3) ∧ b = (2 : Fin 3))), fun _ => True⟩,
      (0 : Fin 3), ?_, ?_⟩
  -- a world where the Truth is 333
  · refine ⟨trivial, ?_, ?_, ?_⟩
    · intro y z hy hz hb
      obtain ⟨_, _, _, ⟨_, _, _, h⟩, _⟩ := hb
      exact hy h
    · intro y hy o
      obtain ⟨_, _, h, _⟩ := o
      exact h rfl
    · intro y hy
      exact ⟨(), trivial, hy, rfl⟩
  · refine ⟨⟨?_, ?_⟩, trivial⟩
    · intro y hy
      exact ⟨⟨(), trivial⟩, fun _ _ => ⟨hy, rfl⟩⟩
    · intro y hy o
      obtain ⟨_, _, h, _⟩ := o
      exact h rfl
  -- a world where it equalizes all, and they have something that is not owed to it
  · refine ⟨trivial, ?_, ?_, ?_⟩
    · intro y z hy hz hb
      obtain ⟨_, _, _, ⟨_, _, _, _, h⟩, _⟩ := hb
      exact hy h
    · intro y hy o
      obtain ⟨_, _, _, h, _⟩ := o
      exact h rfl
    · intro y hy
      exact ⟨true, trivial, rfl, hy, rfl⟩
  · intro h
    have o := (h.all (1 : Fin 3) h10).2 false trivial
    obtain ⟨e, _⟩ := o
    cases e
  -- a world where 333 is, and below it one thing beats another
  · refine ⟨⟨?_, ?_⟩, trivial⟩
    · intro y hy
      exact ⟨⟨(), trivial⟩, fun _ _ => ⟨hy, Or.inl rfl⟩⟩
    · intro y hy o
      obtain ⟨_, _, h, _⟩ := o
      exact h rfl
  · intro d
    obtain ⟨_, level, _, _⟩ := d
    refine level (2 : Fin 3) (1 : Fin 3) h20 h10
      ⟨h21, trivial, trivial, ⟨(), trivial, h10, Or.inr ⟨rfl, rfl⟩⟩, ?_⟩
    intro o
    obtain ⟨_, _, _, h⟩ := o
    cases h with
    | inl h => exact h10 h
    | inr h => exact h21 h.1

def r40 : Rival :=
  { name := "The Ultimate Truth of Godmodes Wiki",
    source := "https://godmodes.fandom.com/wiki/The_Ultimate_Truth_of_Godmodes_Wiki",
    D := d40,
    verdict := v40 }
end Absolute


/-! ## 41 -/

namespace Absolute
/-- THE LARGEST VALID GOOGOLOGISM (the title BIG FOOT was built to hold).

Clause 1, `W.is x`: "valid", as opposed to "ill-defined, and hence" no number at all. A
googologism whose definition collapses names nothing, so to be valid is to exist. The title
is claimed for something that really is there.

Clause 2, `∀ y, y ≠ x → W.is y → Beats x y`: "enormously larger", "rank as the largest valid
googologism". Whatever else is valid, `x` stands above it: the other owes something to `x`
in the ranking, and `x` owes nothing to it. The clause is given its widest scope, every
existing thing and not only numbers, because that is the strongest form of the title. It
covers "nth-order set theory of arbitrarily large n", since every stage that exists is one
of the `y`. It also covers the "naive extension": a number made by adding one to `x` owes
something to `x`, so it does not stand above `x`. Entries that are not valid are not ranked,
just as the text refuses to rank Utter Oblivion, so the clause asks only about `y` that exist.

Left out: that BIG FOOT turned out to be inconsistent. This is the report of how one holder
lost the title, not a claim of the title, and writing it in would make the rival contradict
itself. Left out: that BIG FOOT is built from the oodleverse and the language FOOT. This
tells how one candidate was constructed, and counting it as a debt would weaken the rival.
Left out: how large the margin "enormously" is, since the text gives no measure for it.
Not claimed by the text, and so not added: that the others owe all that they are to `x`, or
that `x` accounts for things that are not valid. -/
def d41 : Definition := fun W x =>
  W.is x ∧ ∀ y : W.Thing, y ≠ x → W.is y → Beats x y

theorem v41 : Verdict d41 := by
  have only : ∀ b : Bool, b ≠ true → b = false := fun b h => by
    cases b with
    | false => rfl
    | true => exact absurd rfl h
  have tf : (true : Bool) ≠ false := by decide
  have ft : (false : Bool) ≠ true := by decide
  exact Verdict.weaker
    (fun _ _ h => ⟨h.2, fun _ ne hy => beats h ne hy⟩)
    ⟨⟨Bool, Bool, fun _ _ => True,
        fun a k b => a = false ∧ b = true ∧ k = true, fun _ => True⟩, true,
      ⟨trivial, fun y ne _ =>
        ⟨fun e => ne e.symm, trivial, trivial,
          ⟨true, trivial, only y ne, rfl, rfl⟩,
          fun ⟨_, _, h, _⟩ => tf h⟩⟩,
      fun h =>
        have ⟨_, all⟩ := h.all false ft
        have ⟨_, _, e⟩ := all false trivial
        ft e⟩

def r41 : Rival := {
  name := "BIG FOOT and the Largest Valid Googologism (Largest valid googologism)",
  source := "https://googology.fandom.com/wiki/Largest_valid_googologism",
  D := d41,
  verdict := v41 }
end Absolute


/-! ## 42 -/

namespace Absolute
/-- The Strongest Character in This Wiki up to This Date (And you Literally Can't say Otherwise).

Clause 1, "Strongest Character in This Wiki up to This Date": it is there, it exists.

Clause 2, "<Insert character here> stomps": "You being completely wrong, or talking about a
profile that you made after reading this". Whatever existing thing is inserted, one of the two
answers holds: either `x` beats it (so whoever named it was wrong), or it was made after reading
this one, and so owes something to `x`. The blank is open to anything, so the clause is not
limited to one wiki, which is the reading best for the rival. The date is rendered by the second
answer: what comes later comes after reading this.

Clause 3, "you Literally Can't say Otherwise", "which is cheating": nothing whatever beats it,
and a later profile written to do so does not count as beating it either.

Clause 4, "It went so high" that "it went full circle and ended up at the bottom": its low place
comes from its own height. Whatever is meant by being at the bottom, no other thing brought it
there. This is taken at full strength, for every way of counting something as the bottom.

Left out: the vulgar name of the tier, which is a joke and claims nothing further; that the
bottom is a defeat, which the text does not say, and which would only be held against the rival;
that the character belongs to a wiki and so owes it something, which the text does not say
either. The text also never says that others owe it ALL that they are, so this is not added. -/
def d42 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → W.is y → Beats x y ∨ Owes y x) ∧
  (∀ y : W.Thing, y ≠ x → ¬ Beats y x) ∧
  (∀ (bottom : W.Aspect → Prop) (y : W.Thing), y ≠ x → ¬ Downs bottom y x)

theorem v42 : Verdict d42 := by
  have tf : ¬ (true = false) := by decide
  have ft : ¬ (false = true) := by decide
  refine Verdict.weaker
    (fun W t h => ⟨h.2, fun y ne hy => Or.inl (beats h ne hy),
      fun y ne => (unharmed h ne).1,
      fun bottom y ne => (unharmed h ne).2.2 bottom⟩) ?_
  refine ⟨⟨Bool, Bool, fun _ _ => True,
    fun a k b => a = false ∧ k = true ∧ b = true, fun _ => True⟩, true,
    ⟨True.intro, ?_, ?_, ?_⟩, ?_⟩
  · intro (y : Bool) ne _
    cases y with
    | true => exact (ne rfl).elim
    | false =>
      exact Or.inl ⟨tf, True.intro, True.intro, ⟨true, True.intro, rfl, rfl, rfl⟩,
        fun ⟨_, _, e, _⟩ => tf e⟩
  · exact fun _ _ ⟨_, _, _, ⟨_, _, e, _⟩, _⟩ => tf e
  · exact fun _ _ _ ⟨_, _, _, _, e, _⟩ => tf e
  · intro h
    have ⟨_, all⟩ := h.all false ft
    have o : false = false ∧ false = true ∧ true = true := all false True.intro
    exact ft o.2.1

def r42 : Rival := { name := "The Strongest Character in This Wiki up to This Date (And you Literally Can't say Otherwise)", source := "https://joke-battles.fandom.com/wiki/The_Strongest_Character_in_This_Wiki_up_to_This_Date_(And_you_Literally_Can%27t_say_Otherwise)", D := d42, verdict := v42 }
end Absolute


/-! ## 43 -/

namespace Absolute
/-- BEYOND OMNIPOTENCE (4chan /co/, anonymous, 2025-08-23).

Clause 1, "Beyond Omnipotence": the thing is put forward as something there is, so `x` exists.

Clause 2, "the set of possible verse structures including U and its framework": `u` runs over
every thing other than `x`, since any of them may be taken as a structure; none is spared for
being merely possible, so existence of `u` is not required. "outside that framework" and "it
simply transcends the category": each such `u` owes something to `x`, and `x` owes nothing to
`u`. Where `u` exists this is exactly `Beats x u`.

Clause 3, "omnipotence is maximal within a framework", "all acts in verse structure U": `o` is
omnipotent in `u` when `o` belongs to `u` (owes something to it) and everything else that
belongs to `u` owes all that it is to `o`. For every framework `u` and every `o` omnipotent in
it, `x` is not that `o` (it is outside the category), `o` owes something to `x`, and `x` owes
nothing to `o`. The rank of `o` inside `u` is left untouched, as the author insists: "not
asserting an impossible act within U".

The reading is universal over frameworks, which is the strongest one: `x` is beyond the
omnipotent of every structure and not only of one chosen U. The text claims to transcend, not
to have made or to be the whole ground of what it transcends, so `Owes` is used for what is
below `x` and not `OwesAll`.

Left out: "No contradiction arises" and "I'm just changing the level of discourse", which are
remarks about the argument and not claims about the thing; that the definition is consistent is
shown by the example world in the proof. -/
def d43 : Definition := fun W x =>
  W.is x ∧
  (∀ u : W.Thing, u ≠ x → Owes u x ∧ ¬ Owes x u) ∧
  (∀ u : W.Thing, u ≠ x → ∀ o : W.Thing,
    (Owes o u ∧ ∀ y : W.Thing, y ≠ o → y ≠ u → Owes y u → OwesAll y o) →
      o ≠ x ∧ Owes o x ∧ ¬ Owes x o)

theorem v43 : Verdict d43 := by
  refine .weaker ?_ ?_
  · intro W t h
    have ow : ∀ y : W.Thing, y ≠ t → Owes y t ∧ ¬ Owes t y := fun y ne =>
      have ⟨⟨k, hk⟩, all⟩ := h.1.all y ne
      ⟨⟨k, hk, all k hk⟩, h.1.free y ne⟩
    refine ⟨h.2, ow, ?_⟩
    intro u hu o ho
    have ne : o ≠ t := fun e => h.1.free u hu (by rw [← e]; exact ho.1)
    exact ⟨ne, ow o ne⟩
  · -- Thing 0 is omnipotent in the framework 1, and 2 is beyond both; but each of them has
    -- an aspect (`false`) that it does not owe to 2.
    have lt : ∀ u : Fin 3, u ≠ 2 → u.val < (2 : Fin 3).val := by decide
    have no : ∀ u : Fin 3, ¬ ((2 : Fin 3).val < u.val) := by decide
    have out : ∀ o u : Fin 3, o.val < u.val → o ≠ 2 := by decide
    have z : (0 : Fin 3) ≠ 2 := by decide
    have ow : ∀ u : Fin 3, u ≠ 2 →
        (∃ k : Bool, True ∧ k = true ∧ u.val < (2 : Fin 3).val) ∧
        ¬ ∃ k : Bool, True ∧ k = true ∧ (2 : Fin 3).val < u.val :=
      fun u hu => ⟨⟨true, trivial, rfl, lt u hu⟩, fun ⟨_, _, _, h⟩ => no u h⟩
    refine ⟨⟨Fin 3, Bool, fun _ _ => True,
      fun (a : Fin 3) (k : Bool) (b : Fin 3) => k = true ∧ a.val < b.val,
      fun _ => True⟩, (2 : Fin 3), ⟨trivial, ow, ?_⟩, ?_⟩
    · intro u hu o ho
      obtain ⟨⟨k, _, _, hlt⟩, _⟩ := ho
      exact ⟨out o u hlt, ow o (out o u hlt)⟩
    · intro h
      have bad : false = true ∧ (0 : Fin 3).val < (2 : Fin 3).val :=
        (h.all (0 : Fin 3) z).2 false trivial
      exact absurd bad.1 (by decide)

def r43 : Rival := {
  name := "The Beyond Omnipotence argument of 4chan /co/",
  source := "https://desuarchive.org/co/thread/150009172/#150010075",
  D := d43,
  verdict := v43 }
end Absolute


/-! ## 44 -/

namespace Absolute

/-- THE TRANSCENDENCE BATTLE. The thing defined is the contestant who says "I am above that",
granted the clauses of both sides, since each side means its clause as a winning one.

1. "something" that fights and answers in every turn: it exists.
2. "omnipotence beyond omnipotence": everything other than it owes all that it is to it, other
   omnipotent things included.
3. "super absolute ... infinite": it is relative to nothing and bounded by nothing, so it owes
   nothing to anything other than it.
4. "if the opponent is omnipotent, something not belonging to that 'omni'": if everything else
   owes all that it is to some opponent, this one still owes that opponent nothing.
5. "if the opponent does not belong, it expands the range of 'omni'": an opponent that owes
   nothing to anyone else is still brought in, and owes all that it is to this one.
6. "Turn 1: erases you by every way of belonging and not belonging": in a contest of any kind,
   whatever counts as the opponent's having lost is owed to this one.
7. "Turn 2: I am above that": it beats every other thing that exists.
8. "Turn 3: I am above that", and turn 4 again: whatever stands above anything at all, this one
   stands above it in turn.

Left out: the noosphere by name, because "inside and outside" it is already every thing of the
world; and the fourth turn's breaking off in mid-word, which is the author's joke and not a claim.
Also left out is that the opponent says the same words back. The text reports two speakers making
one claim, and does not say of one being that it both wins and loses. Demanding that both be right
at once would make the definition contradict itself, so the reading kept is the better one for the
rival: what a speaker claims for itself. By `not_two`, at most one of the two speakers can be
right. -/
def d44 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → OwesAll y x) ∧
  (∀ y : W.Thing, y ≠ x → ¬ Owes x y) ∧
  (∀ y : W.Thing, y ≠ x → (∀ z : W.Thing, z ≠ y → z ≠ x → OwesAll z y) → ¬ Owes x y) ∧
  (∀ y : W.Thing, y ≠ x → (∀ z : W.Thing, z ≠ y → z ≠ x → ¬ Owes y z) → OwesAll y x) ∧
  (∀ y : W.Thing, y ≠ x → ∀ bad : W.Aspect → Prop,
    (∃ k, W.has y k ∧ bad k) → Downs bad x y) ∧
  (∀ y : W.Thing, y ≠ x → W.is y → Beats x y) ∧
  (∀ y z : W.Thing, z ≠ x → Beats z y → Beats x z)

theorem v44 : Verdict d44 :=
  Verdict.same fun W x =>
    ⟨fun ⟨hi, ha, hf, _⟩ => ⟨⟨ha, hf⟩, hi⟩,
     fun h =>
      ⟨h.2,
       h.1.all,
       h.1.free,
       fun y ne _ => h.1.free y ne,
       fun y ne _ => h.1.all y ne,
       fun y ne _ ⟨k, hk, hb⟩ =>
         ⟨fun e => ne e.symm, k, hk, hb, (h.1.all y ne).2 k hk⟩,
       fun _ ne hy => beats h ne hy,
       fun _ _ ne hz => beats h ne hz.2.1⟩⟩

def r44 : Rival :=
  { name := "How Transcendence Battles Go (초월권 배틀 특)"
    source := "https://arca.live/b/versusbattle/102087948"
    D := d44
    verdict := v44 }

end Absolute


/-! ## 45 -/

namespace Absolute
/-- The Book of Omniscience and Omnipotence.

Clause 1. "everything in the old Book is carried out anyway": the Book is there and in force, so it
exists.

Clause 2. "whatever you do, just say it was in the Book"; "that too is already in the Book":
everything other than the Book, with every aspect it has, is the Book's content being carried out,
and so owes all that it is to the Book. This covers the one who erases it, the one who denies it and
opens a future of his own, and the erasing and the denying themselves. It is also how "the truth of
the world, or literally omniscience and omnipotence" is rendered: what everything is, it is by the
Book.

Clause 3. "Misogi makes the Book never have been?"; "to pierce this" one must "deny the truth of the
world", and "even that" is recorded: in a contest of any kind, whatever is counted as being undone,
denied or pierced, nothing other than the Book brings that about in the Book.

Clause 4. "even if you do the crazy thing of making one more Book": take any other thing to which all
the rest owe all that they are, that is, a second Book. The second Book still owes all that it is to
the old one, and so does everything else.

Readings chosen for the rival: the text says the denial of the world's truth "may" already be
recorded; it is taken here as recorded without the "may". The text calls the Book something that
"speaks for" the truth of the world; it is taken as being that truth, not as second to it.

Left out: the remark that no setting is as convenient as this one, which is about the convenience of
the argument and not about the Book; and the name of Misogi, who is covered as one of the things of
the world. -/
def d45 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → OwesAll y x) ∧
  (∀ y : W.Thing, y ≠ x → ∀ bad : W.Aspect → Prop, ¬ Downs bad y x) ∧
  (∀ y : W.Thing, y ≠ x → (∀ z : W.Thing, z ≠ x → z ≠ y → OwesAll z y) →
    OwesAll y x ∧ ∀ z : W.Thing, z ≠ x → OwesAll z x)

theorem v45 : Verdict d45 :=
  .same fun W x =>
    ⟨fun ⟨ex, all, undone, _⟩ =>
      ⟨⟨all, fun y ne ⟨k, hk, o⟩ =>
        undone y ne (fun _ => True) ⟨ne, k, hk, trivial, o⟩⟩, ex⟩,
     fun h =>
      ⟨h.2, h.1.all, fun y ne => (unharmed h ne).2.2,
       fun y ne _ => ⟨h.1.all y ne, h.1.all⟩⟩⟩

def r45 : Rival :=
  { name := "The Book of Omniscience and Omnipotence (전지전능의 서)",
    source := "https://arca.live/b/versusbattle/123931232",
    D := d45,
    verdict := v45 }
end Absolute


/-! ## 46 -/

namespace Absolute
/-- Tier 0: Absolute (Chuing VS board, table of transcendence ranks).

1. "includes characters": the thing ranked here is taken as really there, so `x` exists.

2. "logically no higher state can exist": nothing beats `x`. Since this is said to hold by
logic and not by luck, it is also written at the root: `x` owes nothing to anything, so nothing
in the world has any hold by which it could stand higher.

3. "beyond all forms of extension": whatever extends, or depends on, something else owes
something to it. Every such thing other than `x` owes something to `x`, and if it exists
`x` beats it.

4. "from the tiers below, no form of transcendence can reach it", "regardless of size and number":
take any endless series that starts from a thing below `x`, where each step rises out of the one
before and so owes something to it. The steps may be of any kind and any size. At every step the
result is still not `x`, still owes something to `x`, and `x` owes nothing to it.

5. "mere mention of the word omnipotence is not accepted": no aspect of `x` is owed to anything
else, and so none is owed to a text or a speaker that calls it omnipotent. Its rank is not
the gift of a word.

Not claimed, because the text does not claim it: that `x` is the only one of its tier, or that
its peers owe it anything. The table itself lists nine at tier 0, so a reading that forbade
peers would turn the author's own table against him.
Left out: the names of the nine and the evidence asked for each, which are about who is admitted
and not about what the tier is. -/
def d46 : Definition := fun W x =>
  W.is x ∧
  (∀ y, y ≠ x → ¬ Beats y x ∧ ¬ Owes x y) ∧
  (∀ y z, y ≠ x → z ≠ y → Owes y z → Owes y x ∧ (W.is y → Beats x y)) ∧
  (∀ s : Nat → W.Thing, s 0 ≠ x → Owes (s 0) x → (∀ n, Owes (s (n + 1)) (s n)) →
    ∀ n, s n ≠ x ∧ Owes (s n) x ∧ ¬ Owes x (s n)) ∧
  (∀ w, w ≠ x → ∀ k, W.has x k → ¬ W.owes x k w)

/-- 333 has all of it. It also fits each of nine peers that stand side by side above one lower
thing and owe each other nothing, and none of those nine is 333. -/
theorem v46 : Verdict d46 := by
  refine .weaker ?_ ?_
  · intro W t h
    have low : ∀ y, y ≠ t → Owes y t := fun y ne =>
      have ⟨⟨k, hk⟩, all⟩ := h.1.all y ne
      ⟨k, hk, all k hk⟩
    unfold d46
    refine ⟨h.2, ?_, ?_, ?_, ?_⟩
    · exact fun y ne => ⟨(unharmed h ne).1, h.1.free y ne⟩
    · exact fun y _ ne _ _ => ⟨low y ne, fun hy => beats h ne hy⟩
    · intro s h0 _ step n
      have off : ∀ m, s m ≠ t := by
        intro m
        induction m with
        | zero => exact h0
        | succ m ih =>
          intro e
          have o := step m
          rw [e] at o
          exact h.1.free (s m) ih o
      exact ⟨off n, low _ (off n), h.1.free _ (off n)⟩
    · exact fun w ne k hk o => h.1.free w ne ⟨k, hk, o⟩
  · have sn : ∀ i : Fin 9, (some i : Option (Fin 9)) ≠ none := fun _ e => nomatch e
    have ne10 : (some (1 : Fin 9) : Option (Fin 9)) ≠ some 0 := by decide
    refine ⟨⟨Option (Fin 9), Unit, fun _ _ => True,
      fun a _ b => a = none ∧ b ≠ none, fun _ => True⟩, some (0 : Fin 9), ?_, ?_⟩
    · unfold d46
      refine ⟨trivial, ?_, ?_, ?_, ?_⟩
      · intro y _
        exact ⟨fun ⟨_, _, _, ⟨_, _, o, _⟩, _⟩ => sn 0 o, fun ⟨_, _, o, _⟩ => sn 0 o⟩
      · intro y z ne _ hz
        obtain ⟨_, _, o, _⟩ := hz
        exact ⟨⟨(), trivial, o, sn 0⟩, fun _ =>
          ⟨fun e => ne e.symm, trivial, trivial, ⟨(), trivial, o, sn 0⟩,
            fun ⟨_, _, p, _⟩ => sn 0 p⟩⟩
      · intro s _ h0 step n
        have low : ∀ m, @Eq (Option (Fin 9)) (s m) none := by
          intro m
          cases m with
          | zero =>
            obtain ⟨_, _, o, _⟩ := h0
            exact o
          | succ m =>
            obtain ⟨_, _, o, _⟩ := step m
            exact o
        exact ⟨fun e => sn 0 (e.symm.trans (low n)), ⟨(), trivial, low n, sn 0⟩,
          fun ⟨_, _, p, _⟩ => sn 0 p⟩
      · intro w _ k _ o
        obtain ⟨p, _⟩ := o
        exact sn 0 p
    · intro h
      obtain ⟨⟨k, hk⟩, all⟩ := h.all (some (1 : Fin 9)) ne10
      obtain ⟨p, _⟩ := all k hk
      exact sn 1 p

def r46 : Rival := {
  name := "Tier 0: Absolute, Chuing VS board transcendence table (0티어: 절대)"
  source := "https://m.chuing.net/zboard/zboard.php?id=mvs&no=187922"
  D := d46
  verdict := v46 }
end Absolute


/-! ## 47 -/

namespace Absolute

/-- Nemo, the strongest character I made.
1. `W.is x`: "in Nemo's eyes". Nemo is there, looking down on whoever comes.
2. `¬ Owes x y`: "exception handling, alteration, meta interference, interpretation permanently forbidden". Nothing
   other than Nemo, whether judge, author, system, text or later reading, decides anything of what Nemo is.
3. `Unharmed x y`: "Nemo's defeat, being hit, being shaken". Nothing beats it, nothing ties with it, and in no
   contest, whatever counts there as a loss, a hit or a tremor, is it brought down by anything.
4. `W.owes x k y → ¬ W.has x k ∧ OwesAll y x`: "all content is automatically converted" into a bug's babbling.
   `W.owes x k y` puts some aspect `k` of Nemo, such as a defeat, down to `y`. Whenever this is so, Nemo does not
   have that `k`, and all that `y` is becomes Nemo's to decide: the whole content, not a part of it.
5. `Owes y x ∧ (W.is y → Beats x y)`: "whatever higher-dimensional being, god or system administrator Guest is",
   it is "only a level 800 pest crawling underfoot". Guest can be anyone, so this is said of everything other than
   Nemo, real or not: it owes its low rank to Nemo, and if it exists Nemo stands above it and wins.
Left out: the exact wording of the replacement sentence and the number 800, which are insult and colour; the low
rank they express is in clause 5. The command form ("top-priority absolute command") is rendered as the fact it
commands, which is the best reading for Nemo. The text does not say that Nemo made everything or is the ground of
all that things are; it claims their rank, and the whole content only of what tells against it. So no such claim is
added. -/
def d47 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → ¬ Owes x y) ∧
  (∀ y : W.Thing, y ≠ x → Unharmed x y) ∧
  (∀ y : W.Thing, y ≠ x → ∀ k : W.Aspect, W.owes x k y → ¬ W.has x k ∧ OwesAll y x) ∧
  (∀ y : W.Thing, y ≠ x → Owes y x ∧ (W.is y → Beats x y))

theorem v47 : Verdict d47 := by
  refine Verdict.weaker ?_ ?_
  · intro W t h
    refine ⟨h.2, h.1.free, fun y ne => unharmed h ne, ?_, ?_⟩
    · intro y ne k o
      exact ⟨fun hk => h.1.free y ne ⟨k, hk, o⟩, h.1.all y ne⟩
    · intro y ne
      obtain ⟨⟨k, hk⟩, all⟩ := h.1.all y ne
      exact ⟨⟨k, hk, all k hk⟩, fun hy => beats h ne hy⟩
  · refine ⟨⟨Bool, Bool, fun _ _ => True,
      fun a k b => a = false ∧ k = true ∧ b = true, fun _ => True⟩, true, ?_, ?_⟩
    · refine ⟨trivial, ?_, ?_, ?_, ?_⟩
      · intro y ne h
        obtain ⟨k, _, e, _⟩ := h
        cases e
      · intro y ne
        refine ⟨?_, ?_, ?_⟩
        · intro h
          obtain ⟨_, _, _, ⟨k, _, e, _⟩, _⟩ := h
          cases e
        · intro h
          obtain ⟨_, _, _, _, no⟩ := h
          refine no ⟨fun e => ne e.symm, trivial, trivial,
            ⟨true, trivial, eq_false_of_ne_true ne, rfl, rfl⟩, ?_⟩
          intro h
          obtain ⟨k, _, e, _⟩ := h
          cases e
        · intro bad h
          obtain ⟨_, k, _, _, e, _⟩ := h
          cases e
      · intro y ne k o
        obtain ⟨e, _⟩ := o
        cases e
      · intro y ne
        refine ⟨⟨true, trivial, eq_false_of_ne_true ne, rfl, rfl⟩, fun _ =>
          ⟨fun e => ne e.symm, trivial, trivial,
            ⟨true, trivial, eq_false_of_ne_true ne, rfl, rfl⟩, ?_⟩⟩
        intro h
        obtain ⟨k, _, e, _⟩ := h
        cases e
    · intro h
      have o := (h.all false (show (false : Bool) ≠ true by decide)).2 false trivial
      obtain ⟨_, e, _⟩ := o
      cases e

def r47 : Rival :=
  { name := "Nemo, the strongest character I made (내가 만든 최강의 캐릭터 「네모」)",
    source := "https://zeta-ai.io/ko/plots/aaac55f5-30df-4930-b42f-308f9782c39d/profile",
    D := d47,
    verdict := v47 }

end Absolute


/-! ## 48 -/

namespace Absolute
/-- Beyond nothing (超无之上).

Clause 1. "not a position, not a level, still less a realm or existent": it is not one of the
things that exist. The text denies being an existent of itself in so many words, so this is
written as said. It is also the reading that serves the rival best, since it lets every other
clause hold together: with existence granted, clauses 2, 4 and 5 could hold together only where
nothing else exists.

Clause 2. "It takes part in no system of levels" and "It does not stand over any being": it
beats nothing, is beaten by nothing, and is tied with nothing.

Clause 3. "it is beyond 'above' itself" and "stands over the root of standing over": wherever
one thing stands above another, both the higher and the lower owe all that they are to it, and
it owes nothing to either.

Clause 4. "the starting point where all systems of levels collapse", "the singularity where all
logical consistency falls apart", and "that theory itself would also be un-begun by it": nothing
in any hierarchy, any logic or any future theory holds out against it. This is taken at full
strength, for everything other than it and for all that each thing is.

Clause 5. "a tower destined never to touch its toes": nothing other than it, no definition,
negation or theory included, reaches it in anything. It owes nothing to anything.

Left out: the thousands of characters repeating "absolutely undefinable", and the building of the
tower out of negations. They describe how people try to speak of it and add no claim about it
beyond clause 5. That it is "beyond the act of transcending" is the same claim as clause 3 in
other words. -/
def d48 : Definition := fun W x =>
  ¬ W.is x ∧
  (∀ y : W.Thing, y ≠ x → ¬ Beats x y ∧ ¬ Beats y x ∧ ¬ Ties x y) ∧
  (∀ a b : W.Thing, Beats a b → OwesAll a x ∧ OwesAll b x ∧ ¬ Owes x a ∧ ¬ Owes x b) ∧
  (∀ y : W.Thing, y ≠ x → OwesAll y x) ∧
  (∀ y : W.Thing, y ≠ x → ¬ Owes x y)

theorem v48 : Verdict d48 := by
  have g : ¬ ((true : Bool) = false) := by decide
  refine Verdict.absent (fun _ _ h => h.1)
    ⟨⟨Bool, Unit, fun _ _ => True, fun _ _ b => b = true, fun a => a = false⟩, true, ?_⟩
  refine ⟨g, ?_, ?_, ?_, ?_⟩
  · exact fun y _ => ⟨fun b => g b.2.1, fun b => g b.2.2.1, fun b => g b.2.1⟩
  · intro a b w
    have ha : @Eq Bool a false := w.2.1
    have hb : @Eq Bool b false := w.2.2.1
    refine ⟨⟨⟨(), trivial⟩, fun _ _ => rfl⟩, ⟨⟨(), trivial⟩, fun _ _ => rfl⟩, ?_, ?_⟩
    · intro ⟨_, _, o⟩
      have e : @Eq Bool a true := o
      exact g (e.symm.trans ha)
    · intro ⟨_, _, o⟩
      have e : @Eq Bool b true := o
      exact g (e.symm.trans hb)
  · exact fun y _ => ⟨⟨(), trivial⟩, fun _ _ => rfl⟩
  · intro y ne ⟨_, _, o⟩
    exact ne o

def r48 : Rival := {
  name := "Beyond nothing (超无之上)"
  source := "https://www.bilibili.com/opus/1100382823280279561"
  D := d48
  verdict := v48 }
end Absolute


/-! ## 49 -/

namespace Absolute
/-- THE SUPER-BOUNDLESS REALM (超无境).

Clause 1, "an existence that transcends the omnipotent hierarchy": it is an existence, so it
exists.

Clause 2, "not a part of the omnipotent hierarchy", "not its highest level, nor its lowest":
whatever is a part of a hierarchy, its top and its bottom included, owes its place to that
hierarchy and to the other levels. This has no such place: it owes nothing to anything other
than itself, whether that is the hierarchy as a whole, a level of it, or anything else.

Clause 3, "the ultimate transcendence of the omnipotent hierarchy": the levels are the
all-powerful, who already stand over everything else, and "ultimate" leaves nothing further
that is not transcended. So everything other than it, existing or only described, is under it:
it owes something to it.

Clause 4, "transcends the omnipotent hierarchy", said as a victory: it stands above, and so
wins over, every other thing that exists, each level and the hierarchy itself among them.

The hierarchy is not given a separate predicate. The text does not say which things are its
levels, so the claim is made of all things, which is the strongest reading and covers every
hierarchy anybody can name. For the same reason the definition does not demand that a
hierarchy exist.

Left out: that others owe it ALL that they are. The text says that it transcends the
hierarchy, not that it made it, grounds it, or is the source of all that its levels are. -/
def d49 : Definition := fun W x =>
  W.is x ∧
  (∀ y : W.Thing, y ≠ x → ¬ Owes x y) ∧
  (∀ y : W.Thing, y ≠ x → Owes y x) ∧
  (∀ y : W.Thing, y ≠ x → W.is y → Beats x y)

theorem v49 : Verdict d49 := by
  have key : ∀ y : Bool, y ≠ true → y = false := fun y =>
    match y with
    | false => fun _ => rfl
    | true => fun h => absurd rfl h
  refine .weaker ?_ ?_
  · exact fun W t h =>
      ⟨h.2, h.1.free,
       fun y ne =>
         have ⟨⟨k, hk⟩, all⟩ := h.1.all y ne
         ⟨k, hk, all k hk⟩,
       fun y ne hy => beats h ne hy⟩
  · refine ⟨⟨Bool, Bool, fun _ _ => True,
      fun a k b => a = false ∧ k = true ∧ b = true, fun _ => True⟩, true,
      ⟨trivial, ?_, ?_, ?_⟩, ?_⟩
    · exact fun y _ ⟨_, _, h, _⟩ => Bool.false_ne_true (Eq.symm h)
    · exact fun y ne => ⟨true, trivial, key y ne, rfl, rfl⟩
    · exact fun y ne _ =>
        ⟨fun e => ne (Eq.symm e), trivial, trivial,
         ⟨true, trivial, key y ne, rfl, rfl⟩,
         fun ⟨_, _, h, _⟩ => Bool.false_ne_true (Eq.symm h)⟩
    · exact fun h =>
        have ⟨_, all⟩ := h.all false Bool.false_ne_true
        have ⟨_, hk, _⟩ := all false trivial
        Bool.false_ne_true hk

def r49 : Rival :=
  { name := "The Super-Boundless Realm (超无境)"
    source := "https://zhuanlan.zhihu.com/p/1947596401572819820"
    D := d49
    verdict := v49 }
end Absolute


/-! ## 50 -/

namespace Absolute

/-- The Almighty Great Immortal (全能大仙).

Clause 1, "Almighty" (its name): to be almighty is to decide everything wholly, so every other
thing, of any kind and any time, owes all that it is to it.

Clause 2, "source, master and creator of all concepts of omniscience and omnipotence": a world
does not say which aspects make a thing a concept of omniscience or omnipotence, so the claim is
made for every way of marking them (`marks`). Whatever other thing bears such a mark owes all
that it is to it (source and creator), and if that thing exists, it stands above it (master).

Clause 3, "ultimate source": the search for a source ends in it, so it owes nothing to any other
thing.

Clause 4, "nothing whatever can exceed" its power and authority (from the forum post under the
same name): nothing beats it.

Clause 5, it is "the source, master and creator": this is said of one that is there, so it exists.

These are the readings best for the rival. Clause 1 rests on the name, since the title by itself
speaks only of the concepts of omniscience and omnipotence. Clauses 2 and 4 follow from the
others, and are kept because the text says them.

Left out: "introduction to the setting", which describes the video and not the being; the "if" of
the forum post about making its own setting, which is taken as fulfilled, in the rival's favour;
and the reply that nobody may be called strongest before all works are read, which is
somebody else's and not a claim of the rival. -/
def d50 : Definition := fun W x =>
  (∀ y : W.Thing, y ≠ x → OwesAll y x) ∧
  (∀ marks : W.Aspect → Prop, ∀ y : W.Thing, y ≠ x → (∃ k, W.has y k ∧ marks k) →
    OwesAll y x ∧ (W.is y → Beats x y)) ∧
  (∀ y : W.Thing, y ≠ x → ¬ Owes x y) ∧
  (∀ y : W.Thing, ¬ Beats y x) ∧
  W.is x

theorem v50 : Verdict d50 :=
  Verdict.same fun _ _ =>
    ⟨fun ⟨all, _, free, _, ex⟩ => ⟨⟨all, free⟩, ex⟩,
     fun h =>
      ⟨h.1.all,
       fun _ y ne _ => ⟨h.1.all y ne, fun hy => beats h ne hy⟩,
       h.1.free,
       fun _ b => (unharmed h b.1).1 b,
       h.2⟩⟩

def r50 : Rival :=
  { name := "The Almighty Great Immortal (全能大仙)"
    source := "https://www.bilibili.com/video/BV1YoPVzxERY/"
    D := d50
    verdict := v50 }

end Absolute


/-! ## All of them -/

namespace Absolute

/-- The absolutes set beside 333 here. -/
def rivals : List Rival := [r01, r02, r03, r04, r05, r06, r07, r08, r09, r10, r11, r12, r13, r14, r15, r16, r17, r18, r19, r20, r21, r22, r23, r24, r25, r26, r27, r28, r29, r30, r31, r32, r33, r34, r35, r36, r37, r38, r39, r40, r41, r42, r43, r44, r45, r46, r47, r48, r49, r50]

theorem how_many : rivals.length = 50 := rfl

/-- Beside 333, each of them is 333 itself or stands below it, and harms it in no way. -/
theorem all_of_them : ∀ r ∈ rivals, ∀ (W : World) (t x : W.Thing), Is333 t → r.D W x →
    x = t ∨ (OwesAll x t ∧ ¬ Owes t x ∧ (W.is x → Beats t x) ∧ Unharmed t x) :=
  fun r _ W t x h d => every_definition r.D W t x h d

/-- None of them is an absolute besides 333: what fits one of them and lacks nothing is 333. -/
theorem none_besides : ∀ r ∈ rivals, ∀ (W : World) (t x : W.Thing), Is333 t → r.D W x → Top x → x = t :=
  fun _ _ _ _ _ h _ tx => not_two tx h.1

/-- 333 is possible: a world with it and with other things. -/
theorem possible : ∃ (W : World) (t x : W.Thing), Is333 t ∧ W.is x ∧ x ≠ t :=
  ⟨⟨Bool, Unit, fun _ _ => True, fun a _ b => a = false ∧ b = true, fun _ => True⟩, true, false,
    ⟨⟨fun x ne => ⟨⟨(), trivial⟩, fun _ _ => ⟨by cases x with | false => rfl | true => exact absurd rfl ne, rfl⟩⟩,
      fun _ _ ⟨_, _, o⟩ => Bool.noConfusion o.1⟩, trivial⟩, trivial, Bool.noConfusion⟩

/-! ## Yours

Put your own absolute here in place of this one, and run the file again. -/

/-- It exists, and it wins over everything else that exists. -/
def yours : Definition := fun W x => W.is x ∧ ∀ y : W.Thing, y ≠ x → W.is y → Beats x y

theorem what_becomes_of_yours (W : World) (t x : W.Thing) (h : Is333 t) (d : yours W x) :
    x = t ∨ (OwesAll x t ∧ ¬ Owes t x ∧ (W.is x → Beats t x) ∧ Unharmed t x) :=
  every_definition yours W t x h d

end Absolute

#print axioms Absolute.all_of_them
#print axioms Absolute.none_besides
#print axioms Absolute.possible
#print axioms Absolute.rivals
#print axioms Absolute.what_becomes_of_yours
