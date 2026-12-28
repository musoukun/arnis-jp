scoreboard players remove #l_y arnis 45100
execute store result storage arnis:lift y double 0.0001 run scoreboard players get #l_y arnis
function arnis:lift_jp/put_at with storage arnis:lift
# The buttons go where the screens show the car: behind it, at full speed.
scoreboard players set #l_lag arnis 0
execute if score #l_left arnis matches 6001.. run scoreboard players operation #l_lag arnis = @s arnis.lift_d
execute if score #l_lag arnis matches 0 at @s as @e[type=interaction,tag=arnis.lift_inside,distance=..12] if score @s arnis.lift = #l_id arnis run function arnis:lift_jp/follow with entity @s data
execute if score #l_lag arnis matches 1 at @s positioned ~ ~-0.8 ~ as @e[type=interaction,tag=arnis.lift_inside,distance=..12] if score @s arnis.lift = #l_id arnis run function arnis:lift_jp/follow with entity @s data
execute if score #l_lag arnis matches -1 at @s positioned ~ ~1.2 ~ as @e[type=interaction,tag=arnis.lift_inside,distance=..12] if score @s arnis.lift = #l_id arnis run function arnis:lift_jp/follow with entity @s data
execute at @s as @e[type=marker,tag=arnis.lift_floor,distance=..5.5] if score @s arnis.lift = #l_id arnis unless score @s arnis.lift_f = #l_f arnis run function arnis:lift_jp/pass
