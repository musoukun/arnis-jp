# One lamp: lit when its colour is what its group shows. Cars: 0 green, 1 amber, 2 red (3 is
# red and amber, which Japan does not use, so red). Walkers: 0 red, 1 green.
scoreboard players operation @s arnis.jp = #jp_epoch arnis
scoreboard players set #jp_on arnis 0
execute if entity @s[tag=arnis.jp_a,tag=arnis.jp_g] if score #tl_a arnis matches 0 run scoreboard players set #jp_on arnis 1
execute if entity @s[tag=arnis.jp_a,tag=arnis.jp_y] if score #tl_a arnis matches 1 run scoreboard players set #jp_on arnis 1
execute if entity @s[tag=arnis.jp_a,tag=arnis.jp_r] if score #tl_a arnis matches 2..3 run scoreboard players set #jp_on arnis 1
execute if entity @s[tag=arnis.jp_b,tag=arnis.jp_g] if score #tl_b arnis matches 0 run scoreboard players set #jp_on arnis 1
execute if entity @s[tag=arnis.jp_b,tag=arnis.jp_y] if score #tl_b arnis matches 1 run scoreboard players set #jp_on arnis 1
execute if entity @s[tag=arnis.jp_b,tag=arnis.jp_r] if score #tl_b arnis matches 2..3 run scoreboard players set #jp_on arnis 1
execute if entity @s[tag=arnis.jp_pa,tag=arnis.jp_g] if score #tl_pa arnis matches 1 run scoreboard players set #jp_on arnis 1
execute if entity @s[tag=arnis.jp_pa,tag=arnis.jp_r] if score #tl_pa arnis matches 0 run scoreboard players set #jp_on arnis 1
execute if entity @s[tag=arnis.jp_pb,tag=arnis.jp_g] if score #tl_pb arnis matches 1 run scoreboard players set #jp_on arnis 1
execute if entity @s[tag=arnis.jp_pb,tag=arnis.jp_r] if score #tl_pb arnis matches 0 run scoreboard players set #jp_on arnis 1
execute if score #jp_on arnis matches 1 run function arnis:traffic_jp/lit
execute if score #jp_on arnis matches 0 run function arnis:traffic_jp/dark
