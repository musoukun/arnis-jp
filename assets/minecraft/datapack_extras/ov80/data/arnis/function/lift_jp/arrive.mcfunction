execute as @e[type=marker,tag=arnis.lift_floor] if score @s arnis.lift = #l_id arnis if score @s arnis.lift_y = #l_goal arnis run scoreboard players operation #l_f arnis = @s arnis.lift_f
scoreboard players operation @s arnis.lift_f = #l_f arnis
execute at @s positioned ~ ~4.51 ~ run function arnis:lift_jp/floor_on
execute at @s if entity @s[tag=arnis.lift_ns] positioned ~-2 ~2.5 ~-1.5 as @a[dx=3,dy=4,dz=2,tag=arnis.lift_in] at @s run function arnis:lift_jp/land
execute at @s if entity @s[tag=arnis.lift_ew] positioned ~-1.5 ~2.5 ~-2 as @a[dx=2,dy=4,dz=3,tag=arnis.lift_in] at @s run function arnis:lift_jp/land
playsound minecraft:block.note_block.chime block @a ~ ~6 ~ 0.7 1.2
execute at @s run function arnis:lift_jp/open
function arnis:lift_jp/signs
