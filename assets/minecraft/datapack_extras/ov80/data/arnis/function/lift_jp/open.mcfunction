# As and at the car, standing at a floor. Its own doors and that floor's slide open.
scoreboard players operation #l_id arnis = @s arnis.lift
scoreboard players operation #l_f arnis = @s arnis.lift_f
execute as @e[type=marker,tag=arnis.lift_floor] if score @s arnis.lift = #l_id arnis if score @s arnis.lift_f = #l_f arnis run scoreboard players set @s arnis.lift_q 0
function arnis:lift_jp/lamps
function arnis:lift_jp/side
scoreboard players set #l_leaf arnis -1
execute if score #l_back arnis matches 1 run scoreboard players set #l_leaf arnis -2
execute unless score @s arnis.lift_s matches 1 as @e[type=block_display,tag=arnis.lift_leaf] if score @s arnis.lift = #l_id arnis run function arnis:lift_jp/leaf_open
execute unless score @s arnis.lift_s matches 1 run playsound minecraft:block.iron_door.open block @a ~ ~5 ~ 0.4 0.7
# The way through is clear once the leaves are half open.
execute unless score @s arnis.lift_s matches 1 run scoreboard players set @s arnis.lift_t 90
execute if score @s arnis.lift_s matches 1 if score @s arnis.lift_t matches ..59 run scoreboard players set @s arnis.lift_t 60
scoreboard players set @s arnis.lift_s 1
