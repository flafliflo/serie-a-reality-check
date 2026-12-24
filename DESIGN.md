# Design

## Idea

Quiet pages, a few big moments. White or black space, one large sentence, one number that matters. The energy comes from
real pictures: filmed shots that stop at the kick and show their odds, the stand in Genoa, official clips.

Audience: fans who know the league. Within five seconds they should see a shot, its odds, and who is beating the
prediction.

## Colour

Every colour in `web/style.css` names its light and its dark value. A section with the class `dark` stays dark in both.

- White, light grey and near black for surfaces; one text colour and one softer grey.
- Blue means better than predicted, orange means worse, everywhere and always with a sign or a word.
- Links and buttons are blue. Club colours appear only in crests, line-ups and the glow behind the big game.

## Type

Inter, hosted with the site. The front page on the games page is the one exception: a serif, like a printed paper. Large headlines up to 80px with tight tracking, 17px for reading, 12px for notes. Tabular
figures in tables. Sentence case. Headlines are short sentences written from the data.

## Layout

One centred column, up to 1120px, 800px for tables and text. Cards only for things that can be opened or compared.
Phones get their own arrangement, not a shrunken desktop. Details wait behind tabs or a fold.

## Motion

- **Opening:** first one sentence on what the site is, while the crests move from the predicted table to the real one. After about eight seconds, four filmed shots. Each stops at the kick, draws the angle, shows the odds and plays on in slow motion.
- **The big game:** the two crests run into each other, around a photo of an old meeting where a free one exists. On the start page scrolling drives it.
- **Season:** today's table stands first. Below it, scrolling or one button plays it matchday by matchday.
- **Goal replays:** a small night-time pitch, drawn on a canvas.
- Everything else answers an action. `prefers-reduced-motion` gives still pictures and instant states.

## Voice

Plain and short, in German, Italian and English. "18 points above the prediction", not "overperformance index".
Uncertainty stands beside the number it belongs to, method and sources on their own page.
