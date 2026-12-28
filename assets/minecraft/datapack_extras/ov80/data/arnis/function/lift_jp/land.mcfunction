# The ride is over. Feet that are still under the floor are put on it.
scoreboard players set @s arnis.lift_t 1
execute store result score #l_feet arnis run data get entity @s Pos[1] 10000
execute if score #l_feet arnis >= #l_goal arnis run return 0
execute store result storage arnis:lift y double 0.0001 run scoreboard players get #l_goal arnis
function arnis:lift_jp/put_at with storage arnis:lift
